use laravel::model::model;
use laravel::time::Timestamp;

/// A count of the people passing a parcel's door, bought by a player who is thinking of leasing it.
#[model]
pub struct Survey {
    pub id: i64,
    pub user_id: i64,
    pub parcel_id: i64,
    /// The count covers the day that ended at this hour of the city's clock.
    pub hour: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
