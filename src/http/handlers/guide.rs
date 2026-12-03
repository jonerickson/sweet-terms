use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::http::handlers::city;
use crate::models::User;

pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Guide/Show",
        props! { pins => city::pins(&user).await? },
    ))
}
