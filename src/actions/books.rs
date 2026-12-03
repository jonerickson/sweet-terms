//! The daily close: who is in the red, and what the bank does about it.

use laravel::db;
use laravel::model::update;

use crate::actions::leasing;
use crate::models::{Lease, LeaseStatus, Reason, Shop, User};

/// A player whose books close below zero this many days running is given a fresh start.
pub const DAYS_OF_GRACE: i32 = 2;
/// What a player is left holding after one.
pub const SECOND_BATCH: i64 = 6_000;

/// Settle every lease, then look at every player's balance. Returns how many the bank stepped in for.
pub async fn close_the_day() -> laravel::Result<usize> {
    leasing::collect_rent().await?;

    let mut workouts = 0;
    for user in User::query().get().await? {
        workouts += usize::from(db::transaction(async |_| close(user.id).await).await?);
    }

    Ok(workouts)
}

async fn close(user: i64) -> laravel::Result<bool> {
    let mut user = User::query()
        .filter(User::id.eq(user))
        .lock_for_update()
        .first_or_fail()
        .await?;

    if user.cash >= 0 {
        if user.days_in_the_red > 0 {
            update!(user { days_in_the_red: 0 }).await?;
        }
        return Ok(false);
    }
    if user.days_in_the_red + 1 < DAYS_OF_GRACE {
        update!(user { days_in_the_red += 1 }).await?;
        return Ok(false);
    }

    work_out(&mut user).await?;
    Ok(true)
}

/// "Chapter Cake": the player keeps the lease whose shop has served the most, hands back the
/// rest, and starts again with a float. A comeback, not an ending.
async fn work_out(user: &mut User) -> laravel::Result<()> {
    let mut leases = Lease::query()
        .filter(Lease::user_id.eq(user.id) & Lease::status.eq(LeaseStatus::Active))
        .get()
        .await?;
    let shops = Shop::query().filter(Shop::user_id.eq(user.id)).get().await?;
    let served = |lease: &Lease| {
        let shop = shops.iter().find(|shop| shop.lease_id == lease.id);
        shop.map_or(-1, |shop| shop.served)
    };
    let kept = leases.iter().max_by_key(|lease| served(lease)).map(|lease| lease.id);

    for lease in &mut leases {
        if Some(lease.id) != kept {
            leasing::end(user, lease).await?;
        }
    }
    if user.cash < SECOND_BATCH {
        let float = SECOND_BATCH - user.cash;
        leasing::post_to(user, None, Reason::SecondBatch, float).await?;
    }
    update!(user {
        days_in_the_red: 0,
        second_batches += 1,
    })
    .await?;

    Ok(())
}
