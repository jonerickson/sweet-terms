use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::leasing;
use crate::http::handlers::{city, parcels};
use crate::models::{Parcel, User};

pub async fn store(user: Authenticated<User>, parcel: Parcel) -> laravel::Result<Redirect> {
    if let Err(refusal) = leasing::sign(&user, &parcel).await? {
        parcels::refuse("lease", refusal)?;
    }
    inertia::flash("notice", "Signed. The keys are yours.")?;

    Ok(redirect!(parcels::show, &parcel).with(city::PINS_STALE, true))
}
