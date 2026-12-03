//! Leases: the talks that lead to one, signing, renewal, and the settling of each day's rent.

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::actions::{Refusal, shops};
use crate::models::{Lease, LeaseStatus, LedgerEntry, Negotiation, NegotiationStatus, Parcel, Reason, Shop, User};
use crate::support::negotiation::{ROUNDS, Reply, Terms};

/// A player may hold this many leases at once.
pub const LEASE_CAP: u64 = 5;
/// The deposit is this many days of the first year's rent.
pub const DEPOSIT_DAYS: i64 = 2;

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

    db::transaction(async |_| {
        // Held so that two offers sent at once take their rounds in turn.
        User::locked(user.id).await?;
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
    })
    .await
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
        let mut user = User::locked(user.id).await?;
        let (terms, talks) = on_the_table(&user, parcel).await?;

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

        LedgerEntry::post(&mut user, Some(lease.id), Reason::Deposit, -deposit).await?;
        if terms.allowance > 0 {
            LedgerEntry::post(&mut user, Some(lease.id), Reason::Allowance, terms.allowance).await?;
        }
        if let Some(mut talks) = talks {
            update!(talks {
                status: NegotiationStatus::Agreed
            })
            .await?;
        }
        // Nobody else's talks over this parcel can come to anything now.
        Negotiation::query()
            .filter(Negotiation::parcel_id.eq(parcel.id) & Negotiation::status.eq(NegotiationStatus::Open))
            .delete()
            .await?;

        Ok(Ok(lease))
    })
    .await
}

/// Take up a lease's option to renew: when the term runs out it starts again, at the rent it
/// ended on. It has to be done before the last day.
pub async fn renew(user: &User, parcel: &Parcel) -> laravel::Result<Result<Lease, Refusal>> {
    db::transaction(async |_| {
        let user = User::locked(user.id).await?;
        let Some(mut lease) = held_by(&user, parcel).await? else {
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
    })
    .await
}

/// Bank each running lease's takings, pay its staff and charge its rent for every whole day that
/// has passed since it was last settled, and end the ones that have run their term. Each lease is
/// read again under its tenant's lock, so two runs at once settle a day only once. One lease
/// failing does not hold up the rest; the first failure is returned once they are all done.
pub async fn collect_rent() -> laravel::Result<usize> {
    let due = laravel::now().timestamp().minus(1.days());
    let leases = Lease::query()
        .filter(Lease::status.eq(LeaseStatus::Active) & Lease::charged_through.le(due))
        .get()
        .await?;

    let (mut charged, mut failure) = (0, None);
    for lease in leases {
        match db::transaction(async |_| settle(lease.user_id, lease.id).await).await {
            Ok(days) => charged += days,
            Err(error) => failure = failure.or(Some(error)),
        }
    }

    failure.map_or(Ok(charged), Err)
}

async fn settle(user_id: i64, lease_id: i64) -> laravel::Result<usize> {
    let now = laravel::now().timestamp();
    let mut user = User::locked(user_id).await?;
    let lease = Lease::query()
        .filter(Lease::id.eq(lease_id) & Lease::status.eq(LeaseStatus::Active))
        .lock_for_update()
        .first()
        .await?;
    let Some(mut lease) = lease else { return Ok(0) };
    let mut shop = shops::of(&lease).await?;
    let wage = match shop {
        Some(_) => Parcel::find_or_fail(lease.parcel_id).await?.tier.wage(),
        None => 0,
    };

    let mut charged = 0;
    while lease.charged_through.plus(1.days()) <= now {
        let through = lease.charged_through.plus(1.days());
        if let Some(shop) = &mut shop {
            shops::bank_takings(&mut user, shop).await?;
            // Nobody is paid for a day before the shop opened.
            if shop.created_at < through {
                LedgerEntry::post(&mut user, Some(lease.id), Reason::Wages, -wage * shop.dayparts_open()).await?;
            }
        }

        let day = lease.days_charged();
        if day >= lease.terms.free_days {
            LedgerEntry::post(&mut user, Some(lease.id), Reason::Rent, -lease.terms.rent_on(day)).await?;
            charged += 1;
        }
        update!(lease {
            charged_through: through
        })
        .await?;

        if lease.days_charged() >= lease.terms.days() {
            if lease.renewed_at.is_none() {
                end(&mut user, &mut lease).await?;
                break;
            }
            roll_over(&mut lease).await?;
        }
    }

    Ok(charged)
}

/// Close a lease: its shop shuts, the parcel goes back on the market and the deposit comes home.
pub(crate) async fn end(user: &mut User, lease: &mut Lease) -> laravel::Result<()> {
    LedgerEntry::post(user, Some(lease.id), Reason::DepositReturned, lease.deposit).await?;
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

/// The lease that holds a parcel now, if any.
pub async fn tenant(parcel: &Parcel) -> laravel::Result<Option<Lease>> {
    Lease::first_where(Lease::occupied_parcel_id.eq(parcel.id)).await
}

/// The lease a player holds on a parcel now, if they hold one.
pub async fn held_by(user: &User, parcel: &Parcel) -> laravel::Result<Option<Lease>> {
    Ok(tenant(parcel).await?.filter(|lease| lease.user_id == user.id))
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
