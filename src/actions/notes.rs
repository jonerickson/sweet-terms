//! What a player ought to know today: dates about to pass, parcels earning nothing, and what the
//! last day's trade came to. Worked out from the books each time, so a note lasts only as long as what it is about.

use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Lease, LeaseStatus, LedgerEntry, Negotiation, NegotiationStatus, Parcel, Reason, Shop, User};

/// A date this close is urgent.
const SOON_DAYS: i64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    InTheRed,
    /// An option to renew that has not been taken up and still can be.
    OptionOpen,
    /// A lease about to end with nothing to carry it on.
    LeaseEnding,
    /// A lease with no shop: rent going out and nothing coming in.
    EmptyParcel,
    /// A landlord's answer waiting to be signed or bettered.
    CounterWaiting,
}

#[derive(Debug, Serialize)]
pub struct Note {
    pub kind: Kind,
    pub parcel_id: Option<i64>,
    pub parcel_number: Option<i64>,
    pub due: Option<Timestamp>,
    pub urgent: bool,
}

/// The last day's money, by where it went.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub takings: i64,
    pub costs: i64,
    pub wages: i64,
    pub rent: i64,
    pub other: i64,
    pub net: i64,
}

impl Note {
    fn about(kind: Kind, parcel: Option<&Parcel>, due: Option<Timestamp>, urgent: bool) -> Self {
        Self {
            kind,
            parcel_id: parcel.map(|parcel| parcel.id),
            parcel_number: parcel.map(|parcel| parcel.number),
            due,
            urgent,
        }
    }

    /// The date a lease puts in front of its tenant, if it has one coming.
    fn dated(lease: &Lease, parcel: Option<&Parcel>, now: Timestamp) -> Option<Self> {
        let soon = now.plus(SOON_DAYS.days());
        if lease.renewed_at.is_some() {
            return None;
        }
        match lease.renew_by.filter(|by| *by >= now) {
            Some(by) => Some(Self::about(Kind::OptionOpen, parcel, Some(by), by <= soon)),
            None if lease.ends_at <= soon => Some(Self::about(Kind::LeaseEnding, parcel, Some(lease.ends_at), true)),
            None => None,
        }
    }
}

/// How many of a player's notes will not wait: what the badge on the inbox counts. It needs only
/// the leases, so it is cheap enough to work out on every page.
pub async fn urgent(user: &User) -> laravel::Result<usize> {
    let now = laravel::now().timestamp();
    let dated = Lease::query()
        .filter(Lease::user_id.eq(user.id) & Lease::status.eq(LeaseStatus::Active))
        .get()
        .await?
        .iter()
        .filter_map(|lease| Note::dated(lease, None, now))
        .filter(|note| note.urgent)
        .count();

    Ok(dated + usize::from(user.cash < 0))
}

pub async fn for_player(user: &User) -> laravel::Result<Vec<Note>> {
    let now = laravel::now().timestamp();
    let mut notes = Vec::new();

    if user.cash < 0 {
        notes.push(Note::about(Kind::InTheRed, None, None, true));
    }

    let leases = Lease::query()
        .filter(Lease::user_id.eq(user.id) & Lease::status.eq(LeaseStatus::Active))
        .with(Lease::parcel)
        .get()
        .await?;
    let shops = Shop::query().filter(Shop::user_id.eq(user.id)).get().await?;
    for lease in &leases {
        let parcel: &Parcel = &lease.parcel;
        notes.extend(Note::dated(lease, Some(parcel), now));
        if parcel.kind.has_a_counter() && !shops.iter().any(|shop| shop.lease_id == lease.id) {
            notes.push(Note::about(Kind::EmptyParcel, Some(parcel), None, false));
        }
    }

    let talks: Vec<i64> = Negotiation::query()
        .filter(Negotiation::user_id.eq(user.id) & Negotiation::status.eq(NegotiationStatus::Open))
        .get()
        .await?
        .into_iter()
        .filter(|talk| talk.round > 0)
        .map(|talk| talk.parcel_id)
        .collect();
    for parcel in Parcel::query().filter(Parcel::id.is_in(&talks)).get().await? {
        notes.push(Note::about(Kind::CounterWaiting, Some(&parcel), None, false));
    }

    notes.sort_by_key(|note| (!note.urgent, note.due.is_none(), note.due));
    Ok(notes)
}

pub async fn report(user: &User) -> laravel::Result<Report> {
    let since = laravel::now().timestamp().minus(1.days());
    let entries = LedgerEntry::query()
        .filter(LedgerEntry::user_id.eq(user.id) & LedgerEntry::created_at.gt(since))
        .get()
        .await?;

    let mut report = Report::default();
    for entry in entries {
        match entry.reason {
            Reason::Takings => report.takings += entry.amount,
            Reason::Costs => report.costs += entry.amount,
            Reason::Wages => report.wages += entry.amount,
            Reason::Rent => report.rent += entry.amount,
            _ => report.other += entry.amount,
        }
        report.net += entry.amount;
    }

    Ok(report)
}
