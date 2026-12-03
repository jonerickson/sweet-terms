use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::config::Section;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::config::services::Google;
use crate::http::handlers::{city, login};
use crate::models::User;

pub async fn redirect(Params(provider): Params<Provider>, google: Section<Google>) -> laravel::Result<Redirect> {
    laravel::abort_if(provider != Provider::GOOGLE, 404)?;

    let mut request = social::provider(provider);
    if let Some(domain) = &google.workspace_domain {
        // Only a hint to Google's account chooser. The callback is what enforces it.
        request = request.with([("hd", domain.as_str())]);
    }
    request.redirect()
}

pub async fn callback(
    Params(provider): Params<Provider>,
    google: Section<Google>,
    auth: Auth<User>,
) -> laravel::Result<Redirect> {
    laravel::abort_if(provider != Provider::GOOGLE, 404)?;

    let profile = match social::user(provider).await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return Ok(redirect!(login::show)),
        Err(error) => return Err(error.into()),
    };
    let colleague = google
        .workspace_domain
        .as_deref()
        .is_some_and(|domain| profile.raw["hd"] == domain);
    laravel::abort_if(!colleague, 403)?;

    let Some(user) = find_or_create_user(&profile).await? else {
        inertia::flash("notice", "Google could not confirm your email address.")?;
        return Ok(redirect!(login::show));
    };
    auth.login(&user).remember(true).await?;

    Ok(Redirect::intended(city::show, ()))
}

async fn find_or_create_user(profile: &social::User) -> laravel::Result<Option<User>> {
    let linked = User::first_where(User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id)).await?;
    if linked.is_some() {
        return Ok(linked);
    }
    let Some(email) = profile.verified_email() else {
        return Ok(None);
    };

    if let Some(mut user) = User::first_where(User::email.eq(email)).await? {
        // A password set before the address was proven could be anyone's.
        if user.email_verified_at.is_none() {
            update!(user {
                password: None,
                email_verified_at: laravel::now()
            })
            .await?;
        }
        if user.provider.is_none() {
            update!(user {
                provider: &profile.provider,
                provider_id: &profile.id
            })
            .await?;
        }
        return Ok(Some(user));
    }

    let user = create!(User {
        name: profile.name.as_deref().unwrap_or(email),
        email,
        email_verified_at: laravel::now(),
        provider: &profile.provider,
        provider_id: &profile.id,
    })
    .await?;

    Ok(Some(user))
}
