//! The daily close: who is in the red, and what the bank does about it.

use laravel::db;
use laravel::model::update;

use crate::actions::leasing;
use crate::models::{Lease, LeaseStatus, LedgerEntry, Reason, Shop, User};

/// A player whose books close below zero this many days running is given a fresh start: at the
/// second close in the red, as it stands.
pub const DAYS_OF_GRACE: i32 = 2;
/// What a player is left holding after one.
pub const SECOND_BATCH: i64 = 6_000;

/// Settle every lease, then look at the balance of every player who is in the red or was at the
/// last close. Returns how many the bank stepped in for. One player's close failing does not hold
/// up the rest; the first failure is returned once they are all done.
pub async fn close_the_day() -> laravel::Result<usize> {
    let mut failure = leasing::collect_rent().await.err();

    let players = User::query()
        .filter(User::cash.lt(0) | User::days_in_the_red.gt(0))
        .get()
        .await?;
    let mut workouts = 0;
    for player in players {
        match db::transaction(async |_| close(player.id).await).await {
            Ok(worked_out) => workouts += usize::from(worked_out),
            Err(error) => failure = failure.or(Some(error)),
        }
    }

    failure.map_or(Ok(workouts), Err)
}

async fn close(user: i64) -> laravel::Result<bool> {
    let mut user = User::locked(user).await?;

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
        LedgerEntry::post(user, None, Reason::SecondBatch, float).await?;
    }
    update!(user {
        days_in_the_red: 0,
        second_batches += 1,
    })
    .await?;

    Ok(())
}
