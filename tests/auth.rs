use app::models::User;
use laravel::auth::social::{self, Provider};
use laravel::testing::prelude::*;

fn for_one_workspace() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_WORKSPACE_DOMAIN", "bakery.example")
        .create()
}

#[laravel::test]
async fn the_sign_in_page_renders(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login")
        .equals("dev_sign_in", false);
}

#[laravel::test(app = for_one_workspace)]
async fn colleagues_sign_in_with_google_and_start_with_dough(app: Application) {
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-123")
            .name("Maple Crumb")
            .verified_email("maple@bakery.example")
            .raw(json!({ "hd": "bakery.example" })),
    );

    let response = app.get("/auth/google/callback").await;
    response.assert_redirect_to("/city");

    app.get("/city").with_cookies_from(&response).await.assert_ok();
    app.assert_database_has(
        "users",
        json!({ "email": "maple@bakery.example", "provider_id": "google-123", "cash": 10_000 }),
    )
    .await;
}

#[laravel::test(app = for_one_workspace)]
async fn people_outside_the_workspace_are_refused(app: Application) -> laravel::Result<()> {
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-456")
            .verified_email("stranger@elsewhere.example")
            .raw(json!({ "hd": "elsewhere.example" })),
    );

    app.get("/auth/google/callback").await.assert_forbidden();
    assert_eq!(User::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn nobody_signs_in_until_a_workspace_is_named(app: Application) {
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-789")
            .verified_email("maple@bakery.example")
            .raw(json!({ "hd": "bakery.example" })),
    );

    app.get("/auth/google/callback").await.assert_forbidden();
}

#[laravel::test]
async fn only_google_is_offered(app: Application) {
    app.get("/auth/github/redirect").await.assert_not_found();
}

#[laravel::test]
async fn the_developer_door_is_shut_outside_a_local_machine(app: Application) {
    app.post("/dev/session").await.assert_not_found();
}

#[laravel::test]
async fn signing_out_ends_the_session(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.delete("/session")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login");

    Ok(())
}
