use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::actions::figures;
use crate::http::handlers::city;
use crate::models::{Lease, LedgerEntry, Shop, User};

pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let leases = Lease::query()
        .filter(Lease::user_id.eq(user.id))
        .with(Lease::parcel)
        .order_by(Lease::created_at.desc())
        .limit(40)
        .get()
        .await?;
    let ledger = LedgerEntry::query()
        .filter(LedgerEntry::user_id.eq(user.id))
        .order_by(LedgerEntry::id.desc())
        .limit(40)
        .get()
        .await?;

    let shops = Shop::query().filter(Shop::user_id.eq(user.id)).get().await?;

    Ok(inertia::render(
        "Portfolio/Show",
        props! {
            pins => city::pins(&user).await?,
            nets => figures::nets(&leases).await?,
            leases,
            shops,
            ledger,
        },
    ))
}
