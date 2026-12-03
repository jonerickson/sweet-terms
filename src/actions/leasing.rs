use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::actions::shops;
use crate::models::{Lease, LeaseStatus, LedgerEntry, Negotiation, NegotiationStatus, Parcel, Reason, Shop, User};
use crate::support::negotiation::{ROUNDS, Reply, Terms};

/// A player may hold this many leases at once.
pub const LEASE_CAP: u64 = 5;
/// The deposit is this many days of the first year's rent.
pub const DEPOSIT_DAYS: i64 = 2;

/// Why a landlord would not deal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Taken,
    StillOffended,
    LastWordGiven,
    TooManyLeases,
    CannotAffordDeposit,
    NotLetYet,
    NotYours,
    AlreadyTrading,
    CannotAffordFitOut,
    NoOption,
    OptionLapsed,
    AlreadyRenewed,
    CannotAffordSurvey,
    NothingCounted,
}

impl Refusal {
    pub const fn message(self) -> &'static str {
        match self {
            Self::Taken => "Somebody else holds the lease on this parcel.",
            Self::StillOffended => "The landlord is not taking your calls today. Try again tomorrow.",
            Self::LastWordGiven => "The landlord has given their last word. Sign it or walk away.",
            Self::TooManyLeases => "You already hold five leases, which is as many as anyone may.",
            Self::CannotAffordDeposit => "You cannot cover the deposit.",
            Self::NotLetYet => "Parcels of this kind are let from a later season.",
            Self::NotYours => "You do not hold the lease on this parcel.",
            Self::AlreadyTrading => "There is already a shop here.",
            Self::CannotAffordFitOut => "You cannot cover the fit-out.",
            Self::NoOption => "This lease has no option to renew.",
            Self::OptionLapsed => "The option to renew has lapsed.",
            Self::AlreadyRenewed => "You have already taken up the option.",
            Self::CannotAffordSurvey => "You cannot cover the surveyor's fee.",
            Self::NothingCounted => "Nobody has been counted past this door yet. Try again in an hour.",
        }
    }
}

/// What the landlord will sign as things stand: their answer to the player's last offer, or their
/// asking terms if the player has not made one.
pub async fn on_the_table(user: &User, parcel: &Parcel) -> laravel::Result<(Terms, Option<Negotiation>)> {
    let talks = open_talks(user, parcel).await?;
    let terms = talks
        .as_ref()
        .map_or_else(|| parcel.landlord.asking(parcel.market_rent), |talks| talks.countered);

    Ok((terms, talks))
}

/// Put an offer to the landlord, who accepts it, prices it, or stops talking.
pub async fn offer(user: &User, parcel: &Parcel, terms: Terms) -> laravel::Result<Result<Negotiation, Refusal>> {
    if !parcel.kind.has_a_counter() {
        return Ok(Err(Refusal::NotLetYet));
    }
    if tenant(parcel).await?.is_some() {
        return Ok(Err(Refusal::Taken));
    }
    if is_still_offended(user, parcel).await? {
        return Ok(Err(Refusal::StillOffended));
    }

    let talks = open_talks(user, parcel).await?;
    let round = talks.as_ref().map_or(0, |talks| talks.round) + 1;
    if round > ROUNDS {
        return Ok(Err(Refusal::LastWordGiven));
    }

    let (status, countered) = match parcel.landlord.reply(&terms, parcel.market_rent, round, parcel.number) {
        Reply::Accept => (NegotiationStatus::Open, terms),
        Reply::Counter(counter) => (NegotiationStatus::Open, counter),
        Reply::Walk => (NegotiationStatus::Walked, terms),
    };

    let talks = match talks {
        Some(mut talks) => {
            update!(talks {
                status,
                round,
                offered: terms,
                countered,
            })
            .await?;
            talks
        }
        None => {
            create!(Negotiation {
                user_id: user.id,
                parcel_id: parcel.id,
                status,
                round,
                offered: terms,
                countered,
            })
            .await?
        }
    };

    Ok(Ok(talks))
}

/// End the talks without a deal. The landlord bears no grudge.
pub async fn walk_away(user: &User, parcel: &Parcel) -> laravel::Result<()> {
    if let Some(talks) = open_talks(user, parcel).await? {
        talks.delete().await?;
    }

    Ok(())
}

/// Sign what is on the table: the deposit is taken, the allowance is paid, and the parcel is the
/// player's from this moment.
pub async fn sign(user: &User, parcel: &Parcel) -> laravel::Result<Result<Lease, Refusal>> {
    db::transaction(async |_| {
        let (terms, talks) = on_the_table(user, parcel).await?;
        let mut user = User::query()
            .filter(User::id.eq(user.id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        if !parcel.kind.has_a_counter() {
            return Ok(Err(Refusal::NotLetYet));
        }
        if tenant(parcel).await?.is_some() {
            return Ok(Err(Refusal::Taken));
        }
        let held = Lease::query()
            .filter(Lease::user_id.eq(user.id) & Lease::status.eq(LeaseStatus::Active))
            .count()
            .await?;
        if held >= LEASE_CAP {
            return Ok(Err(Refusal::TooManyLeases));
        }
        let deposit = terms.rent * DEPOSIT_DAYS;
        if user.cash < deposit {
            return Ok(Err(Refusal::CannotAffordDeposit));
        }

        let now = laravel::now().timestamp();
        let ends_at = now.plus(terms.days().days());
        let lease = create!(Lease {
            user_id: user.id,
            parcel_id: parcel.id,
            occupied_parcel_id: parcel.id,
            status: LeaseStatus::Active,
            terms,
            deposit,
            starts_at: now,
            ends_at,
            charged_through: now,
            renew_by: terms.renewal.then(|| ends_at.minus(1.days())),
        })
        .await?;

        post(&mut user, &lease, Reason::Deposit, -deposit).await?;
        if terms.allowance > 0 {
            post(&mut user, &lease, Reason::Allowance, terms.allowance).await?;
        }
        if let Some(mut talks) = talks {
            update!(talks {
                status: NegotiationStatus::Agreed
            })
            .await?;
        }

        Ok(Ok(lease))
    })
    .await
}

/// Take up a lease's option to renew: when the term runs out it starts again, at the rent it
/// ended on. It has to be done before the last day.
pub async fn renew(user: &User, parcel: &Parcel) -> laravel::Result<Result<Lease, Refusal>> {
    let Some(mut lease) = tenant(parcel).await?.filter(|lease| lease.user_id == user.id) else {
        return Ok(Err(Refusal::NotYours));
    };
    if lease.renewed_at.is_some() {
        return Ok(Err(Refusal::AlreadyRenewed));
    }
    let Some(renew_by) = lease.renew_by.filter(|_| lease.terms.renewal) else {
        return Ok(Err(Refusal::NoOption));
    };
    let now = laravel::now().timestamp();
    if now > renew_by {
        return Ok(Err(Refusal::OptionLapsed));
    }
    update!(lease { renewed_at: now }).await?;

    Ok(Ok(lease))
}

/// Bank each running lease's takings and charge its rent for every whole day that has passed
/// since it was last settled, and end the ones that have run their term. Safe to run as often as you like.
pub async fn collect_rent() -> laravel::Result<usize> {
    let leases = Lease::query()
        .filter(Lease::status.eq(LeaseStatus::Active))
        .get()
        .await?;
    let mut charged = 0;
    for lease in leases {
        charged += db::transaction(async |_| settle(lease).await).await?;
    }

    Ok(charged)
}

async fn settle(mut lease: Lease) -> laravel::Result<usize> {
    let now = laravel::now().timestamp();
    let mut user = User::query()
        .filter(User::id.eq(lease.user_id))
        .lock_for_update()
        .first_or_fail()
        .await?;
    let mut charged = 0;
    while lease.charged_through.plus(1.days()) <= now {
        bank_takings(&mut user, &lease).await?;
        pay_wages(&mut user, &lease).await?;

        if lease.days_charged() >= lease.terms.days() {
            if lease.renewed_at.is_none() {
                end(&mut user, &mut lease).await?;
                break;
            }
            roll_over(&mut lease).await?;
        }
        let day = lease.days_charged();

        if day >= lease.terms.free_days {
            let rent = lease.terms.rent_on(day);
            post(&mut user, &lease, Reason::Rent, -rent).await?;
            charged += 1;
        }
        let through = lease.charged_through.plus(1.days());
        update!(lease {
            charged_through: through
        })
        .await?;
    }

    Ok(charged)
}

/// Close a lease: its shop shuts, the parcel goes back on the market and the deposit comes home.
pub(crate) async fn end(user: &mut User, lease: &mut Lease) -> laravel::Result<()> {
    let deposit = lease.deposit;
    post(user, lease, Reason::DepositReturned, deposit).await?;
    Shop::query().filter(Shop::lease_id.eq(lease.id)).delete().await?;
    update!(lease {
        status: LeaseStatus::Ended,
        occupied_parcel_id: None::<i64>,
    })
    .await?;

    Ok(())
}

/// Start a renewed lease's second term: as long again, at the rent the first ended on, with
/// nothing given away and no further option.
async fn roll_over(lease: &mut Lease) -> laravel::Result<()> {
    let terms = Terms {
        rent: lease.terms.rent_on(lease.terms.days() - 1),
        free_days: 0,
        allowance: 0,
        renewal: false,
        ..lease.terms
    };
    let (starts_at, ends_at) = (lease.ends_at, lease.ends_at.plus(terms.days().days()));
    update!(lease {
        terms,
        starts_at,
        ends_at,
        renew_by: None::<laravel::time::Timestamp>,
        renewed_at: None::<laravel::time::Timestamp>,
    })
    .await?;

    Ok(())
}

/// Turn the customers a lease's shop has served since it was last settled into Dough.
pub(crate) async fn bank_takings(user: &mut User, lease: &Lease) -> laravel::Result<()> {
    let shop = Shop::query()
        .filter(Shop::lease_id.eq(lease.id))
        .lock_for_update()
        .first()
        .await?;
    let Some(mut shop) = shop.filter(|shop| shop.visits > 0) else {
        return Ok(());
    };

    let gross = shops::takings(shop.visits, shop.price);
    let served = shop.visits;
    update!(shop { visits -= served }).await?;
    if gross > 0 {
        post(user, lease, Reason::Takings, gross).await?;
        post(user, lease, Reason::Costs, -(gross * shops::STOCK_PERCENT / 100)).await?;
    }

    Ok(())
}

/// Pay a day's staff at a lease's shop. They are paid for the hours kept, busy or not.
async fn pay_wages(user: &mut User, lease: &Lease) -> laravel::Result<()> {
    let Some(shop) = Shop::first_where(Shop::lease_id.eq(lease.id)).await? else {
        return Ok(());
    };
    let wages = Parcel::find_or_fail(lease.parcel_id).await?.tier.wage() * shop.dayparts_open();

    post(user, lease, Reason::Wages, -wages).await
}

/// The lease that holds a parcel now, if any.
pub async fn tenant(parcel: &Parcel) -> laravel::Result<Option<Lease>> {
    Lease::first_where(Lease::occupied_parcel_id.eq(parcel.id)).await
}

async fn open_talks(user: &User, parcel: &Parcel) -> laravel::Result<Option<Negotiation>> {
    Negotiation::first_where(
        Negotiation::user_id.eq(user.id)
            & Negotiation::parcel_id.eq(parcel.id)
            & Negotiation::status.eq(NegotiationStatus::Open),
    )
    .await
}

/// Whether the landlord walked out on this player within the last day.
pub async fn is_still_offended(user: &User, parcel: &Parcel) -> laravel::Result<bool> {
    let since = laravel::now().timestamp().minus(1.days());

    Negotiation::query()
        .filter(
            Negotiation::user_id.eq(user.id)
                & Negotiation::parcel_id.eq(parcel.id)
                & Negotiation::status.eq(NegotiationStatus::Walked)
                & Negotiation::updated_at.gt(since),
        )
        .exists()
        .await
}

pub(crate) async fn post(user: &mut User, lease: &Lease, reason: Reason, amount: i64) -> laravel::Result<()> {
    post_to(user, Some(lease.id), reason, amount).await
}

/// Move Dough into or out of a player's purse and write it in the ledger.
pub(crate) async fn post_to(
    user: &mut User,
    lease_id: Option<i64>,
    reason: Reason,
    amount: i64,
) -> laravel::Result<()> {
    update!(user { cash += amount }).await?;
    create!(LedgerEntry {
        user_id: user.id,
        lease_id,
        reason,
        amount,
        balance: user.cash,
    })
    .await?;

    Ok(())
}
