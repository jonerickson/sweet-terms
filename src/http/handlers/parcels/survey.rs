use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::figures;
use crate::http::handlers::parcels;
use crate::models::{Parcel, User};

pub async fn store(user: Authenticated<User>, parcel: Parcel) -> laravel::Result<Redirect> {
    if let Err(refusal) = figures::commission(&user, &parcel).await? {
        parcels::refuse("survey", refusal)?;
    }
    inertia::flash("notice", "The surveyor's count is in.")?;

    Ok(redirect!(parcels::show, &parcel))
}
