use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::leasing;
use crate::http::handlers::parcels;
use crate::models::{NegotiationStatus, Parcel, User};
use crate::support::negotiation::{Escalation, MAX_ALLOWANCE_DAYS, MAX_FREE_DAYS, MAX_YEARS, Terms};

// The rules below take only literals; this keeps them honest.
const _: () = assert!(MAX_YEARS == 5 && MAX_FREE_DAYS == 10);

#[laravel::input]
#[validate(authenticated)]
pub struct Offer {
    #[validate(required, min_value(1), max_value(5))]
    years: i64,
    #[validate(required, min_value(5))]
    rent: i64,
    escalation: Escalation,
    #[validate(min_value(0), max_value(10))]
    free_days: i64,
    #[validate(min_value(0))]
    allowance: i64,
    renewal: bool,
}

pub async fn store(user: Authenticated<User>, parcel: Parcel, Valid(offer): Valid<Offer>) -> laravel::Result<Redirect> {
    if offer.allowance > parcel.market_rent * MAX_ALLOWANCE_DAYS {
        invalid!(allowance => "No landlord fits out a shop that lavishly.");
    }
    let terms = Terms {
        years: offer.years,
        rent: offer.rent / 5 * 5,
        escalation: offer.escalation,
        free_days: offer.free_days,
        allowance: offer.allowance,
        renewal: offer.renewal,
    };

    match leasing::offer(&user, &parcel, terms).await? {
        Ok(talks) if talks.status == NegotiationStatus::Walked => {
            inertia::flash(
                "notice",
                "That was an insult. The landlord has hung up, and will not pick up again today.",
            )?;
        }
        Ok(talks) if talks.countered == terms => inertia::flash("notice", "Deal. Sign whenever you are ready.")?,
        Ok(_) => {}
        Err(refusal) => parcels::refuse("rent", refusal)?,
    }

    Ok(redirect!(parcels::show, &parcel))
}

pub async fn destroy(user: Authenticated<User>, parcel: Parcel) -> laravel::Result<Redirect> {
    leasing::walk_away(&user, &parcel).await?;

    Ok(redirect!(parcels::show, &parcel))
}
