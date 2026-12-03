use app::actions::Refusal;
use app::actions::leasing::{self, LEASE_CAP};
use app::models::{Landlord, Lease, LeaseStatus, LedgerEntry, Negotiation, NegotiationStatus, Parcel, Reason, User};
use app::support::negotiation::Terms;
use app::testing::terms as offer;
use laravel::model::update;
use laravel::testing::prelude::*;

fn form(terms: &Terms) -> serde_json::Value {
    json!({
        "years": terms.years,
        "rent": terms.rent,
        "escalation": terms.escalation,
        "free_days": terms.free_days,
        "allowance": terms.allowance,
        "renewal": terms.renewal,
    })
}

#[laravel::test]
async fn a_parcel_shows_what_its_landlord_is_asking(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;

    app.get(format!("/city/parcels/{}", parcel.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("City/Parcel")
        .equals("holding", "free")
        .equals("table.rent", 945)
        .equals("offers_left", 3)
        .equals("deposit", 1_890);

    Ok(())
}

#[laravel::test]
async fn a_landlord_counters_a_low_offer_and_the_counter_can_be_signed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;
    let path = format!("/city/parcels/{}", parcel.id);

    app.post(format!("{path}/negotiation"))
        .acting_as(&user)
        .json(form(&offer(700)))
        .await
        .assert_redirect_to(&path);

    let talks = Negotiation::query().first_or_fail().await?;
    assert_eq!(talks.status, NegotiationStatus::Open);
    assert_eq!(talks.round, 1);
    assert!(
        talks.countered.rent > 700 && talks.countered.rent < 945,
        "{:?}",
        talks.countered
    );

    app.post(format!("{path}/lease"))
        .acting_as(&user)
        .await
        .assert_redirect_to(&path);

    let lease = Lease::query().first_or_fail().await?;
    assert_eq!(lease.terms, talks.countered);
    assert_eq!(lease.deposit, talks.countered.rent * 2);
    assert_eq!(user.fresh().await?.unwrap().cash, 10_000 - lease.deposit);
    assert_eq!(talks.fresh().await?.unwrap().status, NegotiationStatus::Agreed);

    app.get(&path)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("holding", "mine")
        .equals("lease.deposit", lease.deposit);

    Ok(())
}

#[laravel::test]
async fn the_landlords_third_answer_is_their_last_word(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;

    for round in 1..=3 {
        let talks = leasing::offer(&user, &parcel, offer(600)).await?.unwrap();
        assert_eq!(talks.round, round);
    }
    assert_eq!(
        leasing::offer(&user, &parcel, offer(600)).await?.unwrap_err(),
        Refusal::LastWordGiven
    );

    leasing::walk_away(&user, &parcel).await?;
    assert_eq!(leasing::offer(&user, &parcel, offer(600)).await?.unwrap().round, 1);

    Ok(())
}

#[laravel::test]
async fn an_insulted_landlord_will_not_talk_until_tomorrow(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().let_by(Landlord::BarbGranite).create().await?;

    let talks = leasing::offer(&user, &parcel, offer(400)).await?.unwrap();
    assert_eq!(talks.status, NegotiationStatus::Walked);
    assert_eq!(
        leasing::offer(&user, &parcel, offer(1_000)).await?.unwrap_err(),
        Refusal::StillOffended
    );

    app.travel(25.hours());
    assert_eq!(
        leasing::offer(&user, &parcel, offer(1_000)).await?.unwrap().status,
        NegotiationStatus::Open
    );

    Ok(())
}

#[laravel::test]
async fn a_parcel_has_one_tenant_at_a_time(app: Application) -> laravel::Result<()> {
    let (first, second) = (User::factory().create().await?, User::factory().create().await?);
    let parcel = Parcel::factory().create().await?;

    leasing::sign(&first, &parcel).await?.unwrap();
    assert_eq!(leasing::sign(&second, &parcel).await?.unwrap_err(), Refusal::Taken);

    app.get(format!("/city/parcels/{}", parcel.id))
        .acting_as(&second)
        .await
        .assert_inertia()
        .equals("holding", "taken")
        .equals("tenant", first.name.as_str())
        .missing("lease.deposit");

    Ok(())
}

#[laravel::test]
async fn nobody_holds_more_than_five_leases_or_signs_without_the_deposit(_app: Application) -> laravel::Result<()> {
    let mut user = User::factory().create().await?;
    update!(user { cash: 1_000_000 }).await?;
    for parcel in Parcel::factory().count(LEASE_CAP as usize).create().await? {
        leasing::sign(&user, &parcel).await?.unwrap();
    }
    let sixth = Parcel::factory().create().await?;
    assert_eq!(leasing::sign(&user, &sixth).await?.unwrap_err(), Refusal::TooManyLeases);

    let mut broke = User::factory().create().await?;
    update!(broke { cash: 100 }).await?;
    assert_eq!(
        leasing::sign(&broke, &sixth).await?.unwrap_err(),
        Refusal::CannotAffordDeposit
    );
    assert_eq!(Lease::query().count().await?, LEASE_CAP);

    Ok(())
}

#[laravel::test]
async fn rent_falls_due_each_day_after_the_free_days(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;
    let terms = Terms {
        years: 1,
        free_days: 2,
        allowance: 500,
        ..offer(1_000)
    };
    leasing::offer(&user, &parcel, terms).await?.unwrap();
    let lease = leasing::sign(&user, &parcel).await?.unwrap();
    let rent = lease.terms.rent;
    assert_eq!(
        (lease.terms.free_days, lease.terms.allowance),
        (2, 500),
        "the landlord only prices the offer"
    );
    let after_signing = 10_000 - 2 * rent + 500;
    assert_eq!(user.fresh().await?.unwrap().cash, after_signing);

    assert_eq!(leasing::collect_rent().await?, 0);

    app.travel(3.days());
    app.travel(1.hours());
    assert_eq!(leasing::collect_rent().await?, 1, "two free days, then one day's rent");
    assert_eq!(
        leasing::collect_rent().await?,
        0,
        "collecting twice charges nothing more"
    );
    assert_eq!(user.fresh().await?.unwrap().cash, after_signing - rent);

    let last = LedgerEntry::query()
        .order_by(LedgerEntry::id.desc())
        .first_or_fail()
        .await?;
    assert_eq!(
        (last.reason, last.amount, last.balance),
        (Reason::Rent, -rent, after_signing - rent)
    );

    Ok(())
}

#[laravel::test]
async fn a_lease_ends_at_its_term_and_the_deposit_comes_back(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;
    leasing::offer(
        &user,
        &parcel,
        Terms {
            years: 1,
            ..offer(1_000)
        },
    )
    .await?
    .unwrap();
    leasing::sign(&user, &parcel).await?.unwrap();

    app.travel(9.days());
    assert_eq!(leasing::collect_rent().await?, 7);

    let lease = Lease::query().first_or_fail().await?;
    assert_eq!(lease.status, LeaseStatus::Ended);
    assert_eq!(user.fresh().await?.unwrap().cash, 10_000 - 7_000);
    assert!(
        leasing::tenant(&parcel).await?.is_none(),
        "the parcel is back on the market"
    );

    Ok(())
}

#[laravel::test]
async fn offers_outside_the_rules_are_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;
    let path = format!("/city/parcels/{}/negotiation", parcel.id);

    app.post(&path)
        .acting_as(&user)
        .json(
            json!({ "years": 9, "rent": 900, "escalation": "fixed", "free_days": 0, "allowance": 0, "renewal": false }),
        )
        .await
        .assert_invalid(&["years"]);
    app.post(&path)
        .acting_as(&user)
        .json(json!({ "years": 2, "rent": 900, "escalation": "fixed", "free_days": 0, "allowance": 90_000, "renewal": false }))
        .await
        .assert_invalid(&["allowance"]);
    assert_eq!(Negotiation::query().count().await?, 0);

    Ok(())
}

async fn a_year_with_an_option(user: &User, parcel: &Parcel) -> laravel::Result<Lease> {
    let terms = Terms {
        years: 1,
        renewal: true,
        ..offer(1_000)
    };
    leasing::offer(user, parcel, terms).await?.unwrap();

    Ok(leasing::sign(user, parcel).await?.unwrap())
}

#[laravel::test]
async fn a_renewed_lease_runs_on_at_the_rent_it_ended_on(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;
    let signed = a_year_with_an_option(&user, &parcel).await?;
    assert!(signed.terms.renewal, "the landlord kept the option in");

    app.travel(3.days());
    app.post(format!("/city/parcels/{}/renewal", parcel.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/city/parcels/{}", parcel.id));
    assert_eq!(
        leasing::renew(&user, &parcel).await?.unwrap_err(),
        Refusal::AlreadyRenewed
    );

    app.travel(6.days());
    leasing::collect_rent().await?;

    let lease = signed.fresh().await?.unwrap();
    assert_eq!(lease.status, LeaseStatus::Active);
    assert_eq!(lease.starts_at, signed.ends_at);
    assert_eq!(lease.terms.rent, signed.terms.rent_on(signed.terms.days() - 1));
    assert!(
        !lease.terms.renewal && lease.renewed_at.is_none(),
        "an option is used once"
    );
    assert_eq!(
        user.fresh().await?.unwrap().cash,
        10_000 - signed.deposit - 9 * signed.terms.rent
    );

    Ok(())
}

#[laravel::test]
async fn an_option_lapses_on_the_last_day_and_only_the_tenant_holds_it(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let (user, stranger) = (User::factory().create().await?, User::factory().create().await?);
    let (parcel, plain) = (Parcel::factory().create().await?, Parcel::factory().create().await?);
    a_year_with_an_option(&user, &parcel).await?;
    leasing::sign(&user, &plain).await?.unwrap();

    assert_eq!(
        leasing::renew(&stranger, &parcel).await?.unwrap_err(),
        Refusal::NotYours
    );
    assert_eq!(leasing::renew(&user, &plain).await?.unwrap_err(), Refusal::NoOption);

    app.travel(6.days());
    app.travel(1.hours());
    assert_eq!(
        leasing::renew(&user, &parcel).await?.unwrap_err(),
        Refusal::OptionLapsed
    );
    app.post(format!("/city/parcels/{}/renewal", parcel.id))
        .acting_as(&user)
        .await
        .assert_invalid(&["renewal"]);

    Ok(())
}

#[laravel::test]
async fn a_lease_ends_on_its_last_day_not_the_day_after(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;
    let year = Terms {
        years: 1,
        ..offer(1_000)
    };
    leasing::offer(&user, &parcel, year).await?.unwrap();
    leasing::sign(&user, &parcel).await?.unwrap();

    app.travel(year.days().days());
    assert_eq!(leasing::collect_rent().await?, 7);
    assert_eq!(Lease::query().first_or_fail().await?.status, LeaseStatus::Ended);

    assert_eq!(leasing::collect_rent().await?, 0, "an ended lease owes nothing more");
    assert_eq!(user.fresh().await?.unwrap().cash, 10_000 - 7_000);

    Ok(())
}

#[laravel::test]
async fn signing_a_parcel_ends_everyone_elses_talks_over_it(_app: Application) -> laravel::Result<()> {
    let (winner, loser) = (User::factory().create().await?, User::factory().create().await?);
    let parcel = Parcel::factory().create().await?;
    leasing::offer(&loser, &parcel, offer(700)).await?.unwrap();

    leasing::sign(&winner, &parcel).await?.unwrap();

    assert_eq!(Negotiation::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn free_rent_for_the_whole_term_is_turned_down_flat(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut parcel = Parcel::factory().create().await?;
    update!(parcel {
        landlord: Landlord::SkipFairweather
    })
    .await?;
    let nothing = Terms {
        years: 1,
        free_days: 7,
        ..offer(1_000)
    };

    let talks = leasing::offer(&user, &parcel, nothing).await?.unwrap();

    assert_eq!(talks.status, NegotiationStatus::Walked);

    Ok(())
}
