//! A way in for a developer's own machine, where there are no Google credentials. Its route is
//! only registered when `APP_ENV` is `local`.

use laravel::auth::Auth;
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::city;
use crate::models::User;

const EMAIL: &str = "developer@sweet-terms.test";

pub async fn store(auth: Auth<User>) -> laravel::Result<Redirect> {
    laravel::abort_if(!laravel::config().app.env.is_local(), 404)?;

    let user = match User::first_where(User::email.eq(EMAIL)).await? {
        Some(user) => user,
        None => {
            create!(User {
                name: "Dev Baker",
                email: EMAIL,
                email_verified_at: laravel::now(),
            })
            .await?
        }
    };
    auth.login(&user).remember(true).await?;

    Ok(redirect!(city::show))
}
