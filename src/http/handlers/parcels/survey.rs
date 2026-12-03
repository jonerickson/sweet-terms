use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::figures;
use crate::http::handlers::parcels;
use crate::models::{Parcel, User};

pub async fn store(user: Authenticated<User>, parcel: Parcel) -> laravel::Result<Redirect> {
    if let Err(refusal) = figures::commission(&user, &parcel).await? {
        invalid!(survey => refusal.message());
    }
    inertia::flash("notice", "The surveyor's count is in.")?;

    Ok(redirect!(parcels::show, &parcel))
}
