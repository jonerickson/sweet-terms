use laravel::testing::prelude::*;

#[laravel::test]
async fn the_spike_pages_render(app: Application) {
    for (path, component) in [("/spikes/agents", "Spikes/Agents"), ("/spikes/replay", "Spikes/Replay")] {
        app.get(path).await.assert_ok().assert_inertia().component(component);
    }
}

#[laravel::test]
async fn an_unknown_spike_is_not_found(app: Application) {
    app.get("/spikes/nope").await.assert_not_found();
}
