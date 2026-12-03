use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::leasing;
use crate::http::handlers::parcels;
use crate::models::{Parcel, User};

pub async fn store(user: Authenticated<User>, parcel: Parcel) -> laravel::Result<Redirect> {
    if let Err(refusal) = leasing::sign(&user, &parcel).await? {
        invalid!(lease => refusal.message());
    }
    inertia::flash("notice", "Signed. The keys are yours.")?;

    Ok(redirect!(parcels::show, &parcel))
}
