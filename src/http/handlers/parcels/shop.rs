use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions::shops;
use crate::http::handlers::{city, parcels};
use crate::models::{Concept, Parcel, Price, User};

#[laravel::input]
#[validate(authenticated)]
pub struct OpenShop {
    concept: Concept,
    price: Price,
}

// The rule below takes only a literal; this keeps it honest.
const _: () = assert!(city_sim::shops::ALL_HOURS == 15);

#[laravel::input]
#[validate(authenticated)]
pub struct Retune {
    price: Price,
    /// One bit each for morning, midday, evening and night. A shop opens for at least one.
    #[validate(min_value(1), max_value(15))]
    hours: i32,
}

pub async fn store(
    user: Authenticated<User>,
    parcel: Parcel,
    Valid(form): Valid<OpenShop>,
) -> laravel::Result<Redirect> {
    if let Err(refusal) = shops::open(&user, &parcel, form.concept, form.price).await? {
        parcels::refuse("concept", refusal)?;
    }
    inertia::flash(
        "notice",
        "The doors are open. Customers will find you within the minute.",
    )?;

    Ok(redirect!(parcels::show, &parcel).with(city::PINS_STALE, true))
}

pub async fn destroy(user: Authenticated<User>, parcel: Parcel) -> laravel::Result<Redirect> {
    if let Err(refusal) = shops::close(&user, &parcel).await? {
        parcels::refuse("shop", refusal)?;
    }
    inertia::flash("notice", "The shop is shut. The parcel is yours to fit out again.")?;

    Ok(redirect!(parcels::show, &parcel).with(city::PINS_STALE, true))
}

pub async fn update(
    user: Authenticated<User>,
    parcel: Parcel,
    Valid(form): Valid<Retune>,
) -> laravel::Result<Redirect> {
    if let Err(refusal) = shops::retune(&user, &parcel, form.price, form.hours).await? {
        parcels::refuse("hours", refusal)?;
    }

    Ok(redirect!(parcels::show, &parcel))
}
