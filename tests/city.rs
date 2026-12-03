use app::models::{Parcel, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_city_shows_a_player_every_parcel(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;

    app.get("/city")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("City/Show")
        .equals("pins.0.id", parcel.id)
        .equals("pins.0.holding", "free")
        .equals("pins.0.door", parcel.door)
        .equals("player.cash", 10_000);

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) {
    app.get("/city").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_city_tables_download_as_binary(app: Application) {
    app.get("/api/world/city")
        .await
        .assert_ok()
        .assert_header("content-type", "application/octet-stream");

    app.get("/api/world/skyline")
        .await
        .assert_ok()
        .assert_header("content-type", "application/octet-stream");

    app.get("/api/world/nonsense").await.assert_not_found();
}

#[laravel::test]
async fn the_city_tables_are_compressed_for_browsers(app: Application) {
    app.get("/api/world/skyline")
        .header("accept-encoding", "gzip")
        .await
        .assert_ok()
        .assert_header("content-encoding", "gzip");
}
