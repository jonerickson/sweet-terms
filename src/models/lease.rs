use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Parcel, User};
use crate::support::negotiation::Terms;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LeaseStatus {
    Active,
    Ended,
}

/// A tenant's hold on a parcel, on the terms they agreed.
#[model]
pub struct Lease {
    pub id: i64,
    pub user_id: i64,
    pub parcel_id: i64,
    /// The parcel while the lease runs, and nothing once it has ended.
    #[serde(skip)]
    pub occupied_parcel_id: Option<i64>,
    pub status: LeaseStatus,
    pub terms: Terms,
    /// Held by the landlord and returned when the lease ends.
    pub deposit: i64,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    /// Rent has been charged for every whole day up to here.
    pub charged_through: Timestamp,
    /// The last moment to take up the option to renew, on a lease that has one.
    pub renew_by: Option<Timestamp>,
    /// When the tenant took up their option. The term rolls over when it runs out.
    pub renewed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub parcel: BelongsTo<Parcel>,
}

impl Lease {
    /// How many whole days of the term rent has been charged for.
    pub fn days_charged(&self) -> i64 {
        self.starts_at.diff_in_days(&self.charged_through)
    }
}
