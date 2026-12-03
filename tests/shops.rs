use app::actions::Refusal;
use app::actions::leasing;
use app::actions::shops;
use app::config::sim::Sim;
use app::models::{Concept, Kind, LedgerEntry, Parcel, Price, Reason, Shop, User};
use laravel::model::update;
use laravel::testing::prelude::*;

async fn tenant_of_a_side_street_shopfront() -> laravel::Result<(User, Parcel)> {
    let user = User::factory().create().await?;
    let mut parcel = Parcel::factory().create().await?;
    update!(parcel { market_rent: 300 }).await?;
    leasing::sign(&user, &parcel).await?.unwrap();

    Ok((user, parcel))
}

#[laravel::test]
async fn a_tenant_fits_out_a_shop_and_the_simulation_hears_of_it(app: Application) -> laravel::Result<()> {
    let (user, parcel) = tenant_of_a_side_street_shopfront().await?;
    let cash = user.fresh().await?.unwrap().cash;

    app.post(format!("/city/parcels/{}/shop", parcel.id))
        .acting_as(&user)
        .json(json!({ "concept": "bakery", "price": "fancy" }))
        .await
        .assert_redirect_to(format!("/city/parcels/{}", parcel.id));

    let shop = Shop::query().first_or_fail().await?;
    assert_eq!((shop.concept, shop.price), (Concept::Bakery, Price::Fancy));
    assert_eq!(user.fresh().await?.unwrap().cash, cash - 5_000, "a main street fit-out");

    let trading = shops::trading(1).await?;
    assert_eq!(trading.len(), 1);
    assert_eq!(trading[0].parcel, parcel.number as u16);
    assert_eq!(trading[0].concept, city_sim::shops::Concept::Bakery);

    Ok(())
}

#[laravel::test]
async fn only_the_tenant_opens_a_shop_and_only_one(_app: Application) -> laravel::Result<()> {
    let (user, parcel) = tenant_of_a_side_street_shopfront().await?;
    let stranger = User::factory().create().await?;

    let refused = shops::open(&stranger, &parcel, Concept::Bakery, Price::Everyday).await?;
    assert_eq!(refused.unwrap_err(), Refusal::NotYours);

    shops::open(&user, &parcel, Concept::Bakery, Price::Everyday)
        .await?
        .unwrap();
    let refused = shops::open(&user, &parcel, Concept::Boutique, Price::Everyday).await?;
    assert_eq!(refused.unwrap_err(), Refusal::AlreadyTrading);

    Ok(())
}

#[laravel::test]
async fn customers_become_takings_when_the_day_is_settled(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, parcel) = tenant_of_a_side_street_shopfront().await?;
    shops::open(&user, &parcel, Concept::CornerGrocer, Price::Everyday)
        .await?
        .unwrap();
    let cash = user.fresh().await?.unwrap().cash;

    // One customer for every citizen is worth 2,200 at everyday prices, whatever the city's size.
    let ordinary = i64::from(laravel::config().section::<Sim>().agents());
    shops::bank_visits(&[(parcel.number as u16, ordinary as u32), (9_999, 50)]).await?;
    assert_eq!(Shop::query().first_or_fail().await?.visits, ordinary);

    app.travel(25.hours());
    leasing::collect_rent().await?;

    let rent = leasing::tenant(&parcel).await?.unwrap().terms.rent;
    assert_eq!(
        user.fresh().await?.unwrap().cash,
        cash + 2_200 - 550 - 4 * 80 - rent,
        "takings, less stock, a main-street day's wages and rent"
    );
    let shop = Shop::query().first_or_fail().await?;
    assert_eq!((shop.visits, shop.served), (0, ordinary));
    let reasons: Vec<Reason> = LedgerEntry::query()
        .order_by(LedgerEntry::id.desc())
        .limit(4)
        .get()
        .await?
        .into_iter()
        .map(|entry| entry.reason)
        .collect();
    assert_eq!(reasons, [Reason::Rent, Reason::Wages, Reason::Costs, Reason::Takings]);

    Ok(())
}

#[laravel::test]
async fn a_dearer_shop_takes_more_from_each_customer(_app: Application) {
    let (bargain, fancy) = (
        shops::takings(75_000, Price::Bargain),
        shops::takings(75_000, Price::Fancy),
    );
    assert_eq!(fancy * 4, bargain * 9);
}

#[laravel::test]
async fn a_tenant_shuts_a_shop_and_keeps_what_it_took(app: Application) -> laravel::Result<()> {
    let (user, parcel) = tenant_of_a_side_street_shopfront().await?;
    shops::open(&user, &parcel, Concept::Bakery, Price::Everyday)
        .await?
        .unwrap();
    let cash = user.fresh().await?.unwrap().cash;
    let customers = i64::from(laravel::config().section::<Sim>().agents());
    shops::bank_visits(&[(parcel.number as u16, customers as u32)]).await?;

    let stranger = User::factory().create().await?;
    app.delete(format!("/city/parcels/{}/shop", parcel.id))
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    app.delete(format!("/city/parcels/{}/shop", parcel.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/city/parcels/{}", parcel.id));

    assert_eq!(Shop::query().count().await?, 0);
    assert_eq!(user.fresh().await?.unwrap().cash, cash + 2_200 - 550);
    assert!(leasing::tenant(&parcel).await?.is_some(), "the lease runs on");
    shops::open(&user, &parcel, Concept::NightSpot, Price::Fancy)
        .await?
        .unwrap();

    Ok(())
}

#[laravel::test]
async fn offices_warehouses_and_yards_are_not_let_yet(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut office = Parcel::factory().create().await?;
    update!(office { kind: Kind::Office }).await?;

    assert_eq!(leasing::sign(&user, &office).await?.unwrap_err(), Refusal::NotLetYet);
    assert!(shops::independent(1, 0, Kind::Office).is_none());

    Ok(())
}

#[laravel::test]
async fn independents_trade_where_nobody_holds_a_lease(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let parcels = Parcel::factory().count(60).create().await?;
    let before = shops::trading(1).await?;
    assert!(
        (10..40).contains(&before.len()),
        "{} of 60 parcels have an independent",
        before.len()
    );

    let taken = parcels
        .iter()
        .find(|parcel| before.iter().any(|shop| shop.parcel == parcel.number as u16))
        .unwrap();
    leasing::sign(&user, taken).await?.unwrap();

    assert_eq!(
        shops::trading(1).await?.len(),
        before.len() - 1,
        "the independent makes way for the tenant"
    );

    Ok(())
}

#[laravel::test]
async fn a_shop_pays_staff_only_for_the_hours_it_keeps(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, parcel) = tenant_of_a_side_street_shopfront().await?;
    shops::open(&user, &parcel, Concept::NightSpot, Price::Everyday)
        .await?
        .unwrap();
    let path = format!("/city/parcels/{}/shop", parcel.id);

    app.put(&path)
        .acting_as(&user)
        .json(json!({ "price": "everyday", "hours": 0 }))
        .await
        .assert_invalid(&["hours"]);
    app.put(&path)
        .acting_as(&user)
        .json(json!({ "price": "fancy", "hours": 0b1100 }))
        .await
        .assert_redirect_to(format!("/city/parcels/{}", parcel.id));

    let trading = shops::trading(1).await?;
    assert_eq!(
        (trading[0].hours, trading[0].price),
        (0b1100, city_sim::shops::Price::Fancy)
    );

    let cash = user.fresh().await?.unwrap().cash;
    app.travel(25.hours());
    leasing::collect_rent().await?;
    let rent = leasing::tenant(&parcel).await?.unwrap().terms.rent;
    assert_eq!(
        user.fresh().await?.unwrap().cash,
        cash - 2 * 80 - rent,
        "evening and night"
    );

    Ok(())
}

#[laravel::test]
async fn changing_the_price_banks_what_was_taken_at_the_old_one(app: Application) -> laravel::Result<()> {
    let (user, parcel) = tenant_of_a_side_street_shopfront().await?;
    shops::open(&user, &parcel, Concept::Bakery, Price::Everyday)
        .await?
        .unwrap();
    let cash = user.fresh().await?.unwrap().cash;
    let customers = i64::from(laravel::config().section::<Sim>().agents());
    shops::bank_visits(&[(parcel.number as u16, customers as u32)]).await?;

    app.put(format!("/city/parcels/{}/shop", parcel.id))
        .acting_as(&user)
        .json(json!({ "price": "fancy", "hours": 0b0001 }))
        .await
        .assert_redirect_to(format!("/city/parcels/{}", parcel.id));

    assert_eq!(
        user.fresh().await?.unwrap().cash,
        cash + 2_200 - 550,
        "everyday prices, not fancy ones"
    );
    assert_eq!(Shop::query().first_or_fail().await?.visits, 0);

    let stranger = User::factory().create().await?;
    app.put(format!("/city/parcels/{}/shop", parcel.id))
        .acting_as(&stranger)
        .json(json!({ "price": "bargain", "hours": 0b1111 }))
        .await
        .assert_forbidden();

    Ok(())
}
