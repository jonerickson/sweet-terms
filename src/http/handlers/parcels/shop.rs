use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::{leasing, shops};
use crate::http::handlers::parcels;
use crate::models::{Concept, Parcel, Price, Shop, User};

#[laravel::input]
#[validate(authenticated)]
pub struct OpenShop {
    concept: Concept,
    price: Price,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Retune {
    price: Price,
    /// One bit each for morning, midday, evening and night.
    hours: i32,
}

pub async fn store(
    user: Authenticated<User>,
    parcel: Parcel,
    Valid(form): Valid<OpenShop>,
) -> laravel::Result<Redirect> {
    if let Err(refusal) = shops::open(&user, &parcel, form.concept, form.price).await? {
        invalid!(concept => refusal.message());
    }
    inertia::flash(
        "notice",
        "The doors are open. Customers will find you within the minute.",
    )?;

    Ok(redirect!(parcels::show, &parcel))
}

pub async fn destroy(user: Authenticated<User>, parcel: Parcel) -> laravel::Result<Redirect> {
    if shops::close(&user, &parcel).await?.is_err() {
        return Err(laravel::abort(403));
    }
    inertia::flash("notice", "The shop is shut. The parcel is yours to fit out again.")?;

    Ok(redirect!(parcels::show, &parcel))
}

pub async fn update(
    user: Authenticated<User>,
    parcel: Parcel,
    Valid(form): Valid<Retune>,
) -> laravel::Result<Redirect> {
    if !(1..=15).contains(&form.hours) {
        invalid!(hours => "A shop has to open for some part of the day.");
    }
    let lease = leasing::tenant(&parcel).await?.filter(|lease| lease.user_id == user.id);
    let Some(lease) = lease else {
        return Err(laravel::abort(403));
    };
    let mut shop = Shop::query()
        .filter(Shop::lease_id.eq(lease.id))
        .first_or_fail()
        .await?;
    shops::retune(&mut shop, form.price, form.hours).await?;

    Ok(redirect!(parcels::show, &parcel))
}
