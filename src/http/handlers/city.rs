use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::actions::shops;
use crate::config::sim::Sim;
use crate::models::{Concept, Lease, Parcel, Shop, User};

/// Who holds a parcel, as far as one player is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Holding {
    Free,
    Mine,
    Taken,
}

/// Enough about a parcel to put a pin on it.
#[derive(Serialize)]
pub struct Pin {
    id: i64,
    number: i64,
    rent: i64,
    /// What a player trades as here, if anyone does.
    shop: Option<Concept>,
    /// What is sold here by anyone at all, an independent included: where citizens are heading.
    trade: Option<Concept>,
    /// The intersection customers arrive at.
    door: i64,
    holding: Holding,
}

#[laravel::auth::page(home)]
pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render("City/Show", props! { pins => pins(&user).await? }))
}

/// Every parcel in the city and who holds it, for the pins over the map.
pub async fn pins(user: &User) -> laravel::Result<Vec<Pin>> {
    let seed = laravel::config().section::<Sim>().seed();
    let parcels = Parcel::query().order_by(Parcel::number.asc()).get().await?;
    let trading: std::collections::HashMap<i64, Concept> = Shop::query()
        .get()
        .await?
        .into_iter()
        .map(|shop| (shop.parcel_id, shop.concept))
        .collect();
    let tenants: std::collections::HashMap<i64, i64> = Lease::query()
        .filter(Lease::occupied_parcel_id.is_not_null())
        .get()
        .await?
        .into_iter()
        .map(|lease| (lease.parcel_id, lease.user_id))
        .collect();

    Ok(parcels
        .into_iter()
        .filter(|parcel| parcel.kind.has_a_counter())
        .map(|parcel| {
            let (shop, tenant) = (trading.get(&parcel.id).copied(), tenants.get(&parcel.id));
            let independent = || shops::independent(seed, parcel.number as u32, parcel.kind);
            Pin {
                id: parcel.id,
                number: parcel.number,
                rent: parcel.market_rent,
                shop,
                trade: shop.or_else(|| {
                    tenant
                        .is_none()
                        .then(independent)
                        .flatten()
                        .map(|(concept, _)| concept.into())
                }),
                door: parcel.door,
                holding: match tenants.get(&parcel.id) {
                    None => Holding::Free,
                    Some(&tenant) if tenant == user.id => Holding::Mine,
                    Some(_) => Holding::Taken,
                },
            }
        })
        .collect())
}
