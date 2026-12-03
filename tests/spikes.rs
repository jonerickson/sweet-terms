use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_spike_pages_render(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    for (path, component) in [("/spikes/agents", "Spikes/Agents"), ("/spikes/replay", "Spikes/Replay")] {
        app.get(path)
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .component(component);
    }
    app.get("/spikes/nope").acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_spikes_are_for_players(app: Application) {
    app.get("/spikes/agents").await.assert_redirect_to("/login");
}
