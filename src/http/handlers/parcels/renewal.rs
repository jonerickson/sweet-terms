use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::leasing;
use crate::http::handlers::parcels;
use crate::models::{Parcel, User};

pub async fn store(user: Authenticated<User>, parcel: Parcel) -> laravel::Result<Redirect> {
    if let Err(refusal) = leasing::renew(&user, &parcel).await? {
        invalid!(renewal => refusal.message());
    }
    inertia::flash("notice", "Renewed. The lease runs on for another term.")?;

    Ok(redirect!(parcels::show, &parcel))
}
