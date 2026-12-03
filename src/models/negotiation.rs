use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::support::negotiation::Terms;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum NegotiationStatus {
    Open,
    Agreed,
    Walked,
}

/// One tenant's talks with the landlord of one parcel.
#[model]
pub struct Negotiation {
    pub id: i64,
    pub user_id: i64,
    pub parcel_id: i64,
    pub status: NegotiationStatus,
    /// How many offers the tenant has made.
    pub round: i64,
    pub offered: Option<Terms>,
    /// What the landlord will sign as things stand.
    pub countered: Terms,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
