use laravel::inertia::{self, Page, props};

#[laravel::auth::page(login)]
pub async fn show() -> Page {
    inertia::render(
        "Auth/Login",
        props! {
            // Nobody has Google credentials on their own machine, so there is another way in there.
            dev_sign_in => laravel::config().app.env.is_local(),
        },
    )
}
