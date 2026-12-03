use app::actions::{leasing, notes, shops};
use app::models::{Concept, Parcel, Price, User};
use app::support::negotiation::{Escalation, Terms};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_inbox_lists_what_needs_a_player_and_when(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let (optioned, empty) = (Parcel::factory().create().await?, Parcel::factory().create().await?);
    let terms = Terms {
        years: 1,
        rent: 1_000,
        escalation: Escalation::Fixed,
        free_days: 0,
        allowance: 0,
        renewal: true,
    };
    leasing::offer(&user, &optioned, terms).await?.unwrap();
    leasing::sign(&user, &optioned).await?.unwrap();
    shops::open(&user, &optioned, Concept::Bakery, Price::Everyday)
        .await?
        .unwrap();
    leasing::sign(&user, &empty).await?.unwrap();
    let user = user.fresh().await?.unwrap();

    let kinds = |list: &[notes::Note]| list.iter().map(|note| (note.kind, note.urgent)).collect::<Vec<_>>();
    assert_eq!(
        kinds(&notes::for_player(&user).await?),
        [(notes::Kind::OptionOpen, false), (notes::Kind::EmptyParcel, false)]
    );

    app.travel(5.days());
    app.get("/inbox")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Inbox/Index")
        .equals("notes.0.kind", "option_open")
        .equals("notes.0.urgent", true)
        .equals("notes.0.parcel_id", optioned.id)
        .equals("player.urgent", 1);

    leasing::renew(&user, &optioned).await?.unwrap();
    assert_eq!(
        kinds(&notes::for_player(&user).await?),
        [(notes::Kind::EmptyParcel, false)],
        "a renewed lease has no date to watch"
    );

    Ok(())
}

#[laravel::test]
async fn the_report_adds_up_the_last_day(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;
    let lease = leasing::sign(&user, &parcel).await?.unwrap();

    app.travel(2.days());
    app.travel(1.hours());
    leasing::collect_rent().await?;

    let report = notes::report(&user).await?;
    assert_eq!(
        (report.rent, report.net),
        (-2 * lease.terms.rent, -2 * lease.terms.rent)
    );

    Ok(())
}
