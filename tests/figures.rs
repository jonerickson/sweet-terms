use app::actions::figures;
use app::actions::leasing::{self, Refusal};
use app::actions::shops;
use app::config::sim::Sim;
use app::models::{Concept, LedgerEntry, Parcel, Price, Reason, Shop, User};
use laravel::model::update;
use laravel::testing::prelude::*;

async fn a_grocer_and_its_keeper() -> laravel::Result<(User, Parcel)> {
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;
    leasing::sign(&user, &parcel).await?.unwrap();
    shops::open(&user, &parcel, Concept::CornerGrocer, Price::Everyday)
        .await?
        .unwrap();

    Ok((user, parcel))
}

#[laravel::test]
async fn a_tenant_reads_the_books_of_their_own_lease(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, parcel) = a_grocer_and_its_keeper().await?;
    let citizens = i64::from(laravel::config().section::<Sim>().agents());
    shops::bank_visits(&[(parcel.number as u16, citizens as u32)]).await?;
    figures::count_passers(&[citizens as u32 * 4]).await?;

    app.travel(25.hours());
    leasing::collect_rent().await?;

    let lease = leasing::tenant(&parcel).await?.unwrap();
    let rent = lease.terms.rent;
    app.get(format!("/city/parcels/{}", parcel.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("City/Parcel")
        .equals("prospect", ())
        .equals("books.days_counted", 1)
        .equals("books.customers_a_day", citizens)
        .equals("books.days.13.takings", 2_200)
        .equals("books.days.13.costs", -550)
        .equals("books.days.13.wages", -320)
        .equals("books.days.13.net", 2_200 - 550 - 320 - rent)
        .equals("books.days.12.net", 0)
        .equals("books.rent_percent", rent * 100 / 2_200)
        .equals(
            "books.break_even",
            shops::customers_to_clear(rent + 320, Price::Everyday),
        );

    app.get("/portfolio")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("nets.0.0", lease.id)
        .equals("nets.0.1.13", 2_200 - 550 - 320 - rent);

    let shop = Shop::query().first_or_fail().await?;
    let books = figures::books(&lease, &parcel, Some(&shop)).await?;
    let busy: Vec<_> = books.parts.iter().filter(|part| part.customers > 0).collect();
    assert_eq!(busy.len(), 1, "everyone came in the one hour");
    assert_eq!((busy[0].passers, busy[0].earns), (citizens * 4, 1_650));

    Ok(())
}

#[laravel::test]
async fn enough_customers_to_break_even_do_break_even(_app: Application) {
    for price in [Price::Bargain, Price::Everyday, Price::Fancy] {
        let customers = shops::customers_to_clear(1_220, price);
        let clears = |customers| shops::takings(customers, price) * (100 - shops::STOCK_PERCENT) / 100;
        assert!(clears(customers + 100) >= 1_220 && clears(customers - 400) < 1_220);
    }
}

#[laravel::test]
async fn the_books_say_what_stands_out_and_no_more(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (_, parcel) = a_grocer_and_its_keeper().await?;
    figures::count_passers(&[900]).await?;
    app.travel(2.hours());

    let lease = leasing::tenant(&parcel).await?.unwrap();
    let shop = Shop::query().first_or_fail().await?;
    let books = figures::books(&lease, &parcel, Some(&shop)).await?;
    assert_eq!(books.findings.len(), 1);
    assert!(
        books.findings[0].ends_with("costs Ð80 a day to staff and brings in Ð0 after stock."),
        "{:?}",
        books.findings
    );

    let empty = figures::books(&lease, &parcel, None).await?;
    assert!(empty.findings[0].contains("has no shop"), "{:?}", empty.findings);

    Ok(())
}

#[laravel::test]
async fn a_prospect_learns_how_busy_a_door_is_but_not_the_number(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let mut parcel = Parcel::factory().create().await?;
    update!(parcel {
        door: 1,
        market_rent: 990
    })
    .await?;
    a_grocer_and_its_keeper().await?;

    let unseen = figures::prospect(&user, &parcel).await?;
    assert_eq!(unseen.footfall, [None; 4], "nobody has been counted yet");
    assert_eq!(unseen.rivals, [(Concept::CornerGrocer, 1)]);
    assert_eq!(unseen.rent_against_typical, 10);

    figures::count_passers(&[40, 4_000]).await?;
    laravel::cache::forget("figures:band-edges").await?;
    app.travel(1.hours());

    app.get(format!("/city/parcels/{}", parcel.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("books", ())
        .equals("prospect.count", ())
        .equals("prospect.fee", 990);
    let seen = figures::prospect(&user, &parcel).await?;
    assert_eq!(seen.footfall.iter().flatten().count(), 1);
    assert!(seen.footfall.contains(&Some(figures::Band::Heaving)));

    Ok(())
}

#[laravel::test]
async fn a_surveyor_sells_the_exact_count_for_a_day_of_rent(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;
    let cash = user.cash;

    let refused = figures::commission(&user, &parcel).await?;
    assert_eq!(refused.unwrap_err(), Refusal::NothingCounted);

    figures::count_passers(&[1_234]).await?;
    app.travel(1.hours());
    app.post(format!("/city/parcels/{}/survey", parcel.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/city/parcels/{}", parcel.id));

    assert_eq!(user.fresh().await?.unwrap().cash, cash - parcel.market_rent);
    let entry = LedgerEntry::query()
        .order_by(LedgerEntry::id.desc())
        .first_or_fail()
        .await?;
    assert_eq!((entry.reason, entry.lease_id), (Reason::Survey, None));
    let count = figures::prospect(&user, &parcel).await?.count.unwrap();
    assert_eq!(count.hours.iter().sum::<i64>(), 1_234);

    let stranger = User::factory().create().await?;
    assert!(
        figures::prospect(&stranger, &parcel).await?.count.is_none(),
        "a count is its buyer's alone"
    );

    let mut pauper = User::factory().create().await?;
    update!(pauper { cash: 10 }).await?;
    let refused = figures::commission(&pauper, &parcel).await?;
    assert_eq!(refused.unwrap_err(), Refusal::CannotAffordSurvey);

    Ok(())
}
