pub mod lease;
pub mod negotiation;
pub mod renewal;
pub mod shop;
pub mod survey;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use laravel::validation::invalid;

use crate::actions::{Refusal, figures, leasing, shops};
use crate::http::handlers::city::Holding;
use crate::models::{Parcel, Shop, User};
use crate::support::negotiation::{MAX_ALLOWANCE_DAYS, MAX_FREE_DAYS, MAX_YEARS, ROUNDS};

pub async fn show(user: Authenticated<User>, parcel: Parcel) -> laravel::Result<Page> {
    let lease = leasing::tenant(&parcel).await?;
    let holding = match &lease {
        None => Holding::Free,
        Some(lease) if lease.user_id == user.id => Holding::Mine,
        Some(_) => Holding::Taken,
    };
    let tenant = match &lease {
        Some(lease) if holding == Holding::Taken => User::find(lease.user_id).await?.map(|tenant| tenant.name),
        _ => None,
    };
    let shop = match &lease {
        Some(lease) if holding == Holding::Mine => Shop::first_where(Shop::lease_id.eq(lease.id)).await?,
        _ => None,
    };
    let books = match &lease {
        Some(lease) if holding == Holding::Mine => Some(figures::trade_books(lease, &parcel, shop.as_ref()).await?),
        _ => None,
    };
    let prospect = match holding {
        Holding::Free if parcel.kind.has_a_counter() => Some(figures::prospect(&user, &parcel).await?),
        _ => None,
    };
    let (table, talks) = leasing::on_the_table(&user, &parcel).await?;
    let offers_left = ROUNDS - talks.as_ref().map_or(0, |talks| talks.round);

    Ok(inertia::render(
        "City/Parcel",
        props! {
            parcel => &parcel,
            holding,
            books,
            prospect,
            tenant,
            lease => lease.filter(|_| holding == Holding::Mine),
            lettable => parcel.kind.has_a_counter(),
            takings_so_far => shop.as_ref().map(|shop| shops::takings(shop.visits, shop.price)),
            shop,
            fit_out => parcel.tier.fit_out(),
            stock_percent => shops::STOCK_PERCENT,
            wage => parcel.tier.wage(),
            table,
            effective_rent => table.effective_rent(),
            asking => parcel.landlord.asking(parcel.market_rent),
            offered => talks.and_then(|talks| talks.offered),
            offers_left,
            offended => leasing::is_still_offended(&user, &parcel).await?,
            deposit => table.rent * leasing::DEPOSIT_DAYS,
            limits => props! {
                years => MAX_YEARS,
                free_days => MAX_FREE_DAYS,
                allowance => parcel.market_rent * MAX_ALLOWANCE_DAYS,
            },
        },
    ))
}

/// Turn down what a player asked for. Somebody else's parcel is forbidden outright; anything
/// else goes back to the form as an error on `field`.
pub(crate) fn refuse(field: &str, refusal: Refusal) -> laravel::Result<()> {
    if refusal == Refusal::NotYours {
        return Err(laravel::abort(403));
    }
    invalid!(field.to_string() => refusal.message());
}
