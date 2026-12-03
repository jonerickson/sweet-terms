use app::actions::books::{self, DAYS_OF_GRACE, SECOND_BATCH};
use app::actions::{leasing, shops};
use app::models::{Concept, Lease, LeaseStatus, LedgerEntry, Parcel, Price, Reason, Shop, User};
use laravel::model::update;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_player_in_the_red_gets_a_day_of_grace_then_a_fresh_start(_app: Application) -> laravel::Result<()> {
    let mut user = User::factory().create().await?;
    update!(user { cash: 100_000 }).await?;
    let parcels = Parcel::factory().count(3).create().await?;
    for parcel in &parcels {
        leasing::sign(&user, parcel).await?.unwrap();
    }
    for parcel in &parcels[..2] {
        shops::open(&user, parcel, Concept::Bakery, Price::Everyday)
            .await?
            .unwrap();
    }
    shops::bank_visits(&[(parcels[1].number as u16, 40)]).await?;
    let mut best = Shop::first_where(Shop::parcel_id.eq(parcels[1].id)).await?.unwrap();
    update!(best { served: 900 }).await?;
    update!(user { cash: -500 }).await?;

    assert_eq!(books::close_the_day().await?, 0);
    assert_eq!(user.fresh().await?.unwrap().days_in_the_red, DAYS_OF_GRACE - 1);

    assert_eq!(books::close_the_day().await?, 1);
    let user = user.fresh().await?.unwrap();
    assert_eq!(
        (user.cash, user.days_in_the_red, user.second_batches),
        (SECOND_BATCH, 0, 1)
    );

    let held = Lease::query()
        .filter(Lease::status.eq(LeaseStatus::Active))
        .get()
        .await?;
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].parcel_id, parcels[1].id, "the busiest shop is the one kept");
    assert_eq!(Shop::query().count().await?, 1);

    let last = LedgerEntry::query()
        .order_by(LedgerEntry::id.desc())
        .first_or_fail()
        .await?;
    assert_eq!(
        (last.reason, last.lease_id, last.balance),
        (Reason::SecondBatch, None, SECOND_BATCH)
    );

    Ok(())
}

#[laravel::test]
async fn climbing_back_into_the_black_clears_the_count(_app: Application) -> laravel::Result<()> {
    let mut user = User::factory().create().await?;
    update!(user { cash: -1 }).await?;
    books::close_the_day().await?;

    update!(user { cash: 5 }).await?;
    assert_eq!(books::close_the_day().await?, 0);
    let user = user.fresh().await?.unwrap();
    assert_eq!((user.cash, user.days_in_the_red, user.second_batches), (5, 0, 0));

    Ok(())
}
