use city_sim::rng::mix;
use city_sim::shops as sim;
use laravel::db::{self, col, values};
use laravel::model::{create, update};

use crate::actions::figures;
use crate::actions::leasing::{self, Refusal};
use crate::config::sim::Sim;
use crate::models::{Concept, Kind, Lease, LeaseStatus, Parcel, Price, Reason, Shop, User};

const INDEPENDENT_SALT: u32 = 0x494E_4450;
/// Of the parcels nobody leases, this share are traded from by independents: shopkeepers who
/// belong to no player and make way for whoever signs the lease.
const INDEPENDENT_PERCENT: u32 = 40;
/// Of what a shop takes, this share goes on stock. Wages are paid by the hours kept, not the trade.
pub const STOCK_PERCENT: i64 = 25;
/// What a thousand customers spend at everyday prices in a city of `SPEND_SET_FOR_CITIZENS`.
/// Set from a whole simulated day of `sim:bench --shops`, where a side-street shop serves about
/// 57,000, one on a main street 107,000 and one on a market square 259,000: at this rate the
/// ordinary shop in each clears its stock, wages and rent, and a poorly placed one does not.
const DOUGH_PER_THOUSAND_CUSTOMERS: i64 = 22;
/// A bigger city sends every shop more customers, each worth less, so that a shop earns the same.
const SPEND_SET_FOR_CITIZENS: i64 = 100_000;

/// What a number of customers were worth to a shop. Where the shop is does not come into it:
/// a better address earns more only by the customers who actually pass.
pub fn takings(visits: i64, price: Price) -> i64 {
    let citizens = i64::from(laravel::config().section::<Sim>().agents()).max(1);
    visits * price.spend() * DOUGH_PER_THOUSAND_CUSTOMERS * SPEND_SET_FOR_CITIZENS
        / (Price::Everyday.spend() * 1_000 * citizens)
}

/// Fit out a leased parcel and open its doors.
pub async fn open(
    user: &User,
    parcel: &Parcel,
    concept: Concept,
    price: Price,
) -> laravel::Result<Result<Shop, Refusal>> {
    db::transaction(async |_| {
        let mut user = User::query()
            .filter(User::id.eq(user.id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let Some(lease) = leasing::tenant(parcel).await?.filter(|lease| lease.user_id == user.id) else {
            return Ok(Err(Refusal::NotYours));
        };
        if !parcel.kind.has_a_counter() {
            return Ok(Err(Refusal::NotLetYet));
        }
        if Shop::query().filter(Shop::lease_id.eq(lease.id)).exists().await? {
            return Ok(Err(Refusal::AlreadyTrading));
        }
        let fit_out = parcel.tier.fit_out();
        if user.cash < fit_out {
            return Ok(Err(Refusal::CannotAffordFitOut));
        }

        leasing::post(&mut user, &lease, Reason::FitOut, -fit_out).await?;
        let shop = create!(Shop {
            user_id: user.id,
            lease_id: lease.id,
            parcel_id: parcel.id,
            parcel_number: parcel.number,
            concept,
            price,
            hours: i32::from(sim::ALL_HOURS),
        })
        .await?;

        Ok(Ok(shop))
    })
    .await
}

/// Shut a shop for good, banking what it took first. The fit-out is not refunded.
pub async fn close(user: &User, parcel: &Parcel) -> laravel::Result<Result<(), Refusal>> {
    db::transaction(async |_| {
        let mut user = User::query()
            .filter(User::id.eq(user.id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let Some(lease) = leasing::tenant(parcel).await?.filter(|lease| lease.user_id == user.id) else {
            return Ok(Err(Refusal::NotYours));
        };
        leasing::bank_takings(&mut user, &lease).await?;
        Shop::query().filter(Shop::lease_id.eq(lease.id)).delete().await?;

        Ok(Ok(()))
    })
    .await
}

/// Move the price dial and set the hours. It costs nothing, and the city notices within seconds.
pub async fn retune(shop: &mut Shop, price: Price, hours: i32) -> laravel::Result<()> {
    update!(shop { price, hours }).await?;

    Ok(())
}

/// Every shop trading in the city, for the simulation: the players' own, and an independent in
/// some of the parcels nobody has leased.
pub async fn trading(seed: u64) -> laravel::Result<Vec<sim::Shop>> {
    let parcels = Parcel::query().get().await?;
    let shops = Shop::query().get().await?;
    let leased: Vec<i64> = Lease::query()
        .filter(Lease::status.eq(LeaseStatus::Active))
        .get()
        .await?
        .into_iter()
        .map(|lease| lease.parcel_id)
        .collect();

    Ok(parcels
        .into_iter()
        .filter_map(|parcel| {
            let (concept, price, hours) = match shops.iter().find(|shop| shop.parcel_id == parcel.id) {
                Some(shop) => (shop.concept.into(), shop.price.into(), shop.hours as u8),
                None if leased.contains(&parcel.id) => return None,
                None => {
                    let (concept, price) = independent(seed, parcel.number as u32, parcel.kind)?;
                    (concept, price, sim::ALL_HOURS)
                }
            };
            Some(sim::Shop {
                parcel: parcel.number as u16,
                door: parcel.door as u16,
                concept,
                price,
                hours,
            })
        })
        .collect())
}

/// The independent trading from an unleased parcel, if there is one.
pub fn independent(seed: u64, number: u32, kind: Kind) -> Option<(sim::Concept, sim::Price)> {
    let roll = mix(seed as u32 ^ INDEPENDENT_SALT, number, 0);
    (kind.has_a_counter() && roll % 100 < INDEPENDENT_PERCENT).then(|| {
        (
            sim::Concept::ALL[(roll >> 8) as usize % sim::Concept::ALL.len()],
            sim::Price::ALL[(roll >> 16) as usize % sim::Price::ALL.len()],
        )
    })
}

/// Record the customers the simulation counted through each parcel's door, in the shop's till
/// and against the hour. Customers of independents, who keep no books, are dropped.
pub async fn bank_visits(visits: &[(u16, u32)]) -> laravel::Result<()> {
    let hour = figures::hour_now()?;
    for shop in Shop::query().get().await? {
        let counted = visits
            .iter()
            .find(|&&(parcel, _)| i64::from(parcel) == shop.parcel_number);
        let Some(&(_, customers)) = counted else { continue };
        let customers = i64::from(customers);
        db::table("shops")
            .filter(col("id").eq(shop.id))
            .update(values! { visits: col("visits") + customers, served: col("served") + customers })
            .await?;
        figures::count_customers(shop.lease_id, hour, customers).await?;
    }

    Ok(())
}

/// How many customers a day it takes, at a price, to bring in a sum after paying for their stock.
pub fn customers_to_clear(dough: i64, price: Price) -> i64 {
    let citizens = i64::from(laravel::config().section::<Sim>().agents()).max(1);
    let gross = dough * 100 / (100 - STOCK_PERCENT);
    let each_thousand = price.spend() * DOUGH_PER_THOUSAND_CUSTOMERS * SPEND_SET_FOR_CITIZENS;
    (gross * Price::Everyday.spend() * 1_000 * citizens + each_thousand - 1) / each_thousand
}
