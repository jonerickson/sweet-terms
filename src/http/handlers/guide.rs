use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::models::User;

pub async fn show(_: Authenticated<User>) -> Page {
    inertia::render("Guide/Show", props! {})
}
