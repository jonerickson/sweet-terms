use laravel::auth::Auth;
use laravel::prelude::*;

use crate::http::handlers::login;
use crate::models::User;

pub async fn destroy(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(redirect!(login::show))
}
