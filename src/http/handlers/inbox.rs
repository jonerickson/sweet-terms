use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::actions::notes;
use crate::models::User;

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Inbox/Index",
        props! {
            notes => notes::for_player(&user).await?,
            report => notes::report(&user).await?,
        },
    ))
}
