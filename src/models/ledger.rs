use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Deposit,
    DepositReturned,
    Allowance,
    Rent,
    /// What a day's trade brought in.
    Takings,
    /// The stock that trade used up.
    Costs,
    /// A day's staff, for the hours the shop keeps.
    Wages,
    FitOut,
    /// The bank's fresh start for a player who went under.
    SecondBatch,
    /// A count of the people passing a parcel, bought before deciding on it.
    Survey,
}

/// One movement of a player's Dough, and what they had afterwards.
#[model]
pub struct LedgerEntry {
    pub id: i64,
    pub user_id: i64,
    pub lease_id: Option<i64>,
    pub reason: Reason,
    /// Positive into the player's purse, negative out of it.
    pub amount: i64,
    pub balance: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl LedgerEntry {
    /// Move Dough into or out of a player's purse and write it down.
    pub async fn post(user: &mut User, lease_id: Option<i64>, reason: Reason, amount: i64) -> laravel::Result<()> {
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
}
