use app::actions::leasing;
use app::models::{Parcel, User};
use laravel::model::update;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_ladder_ranks_players_by_what_they_are_worth(app: Application) -> laravel::Result<()> {
    let (me, mut rival) = (User::factory().create().await?, User::factory().create().await?);
    update!(rival { cash: 12_000 }).await?;
    leasing::sign(&me, &Parcel::factory().create().await?).await?.unwrap();

    app.get("/ladder")
        .acting_as(&me)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Ladder/Index")
        .equals("rungs.0.name", rival.name.as_str())
        .equals("rungs.0.worth", 12_000)
        .equals("rungs.1.me", true)
        .equals("rungs.1.worth", 10_000);

    Ok(())
}
