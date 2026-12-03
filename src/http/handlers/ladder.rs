use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::http::handlers::city;
use crate::models::{Lease, LeaseStatus, Shop, User};

#[derive(Serialize)]
struct Rung {
    name: String,
    /// Dough in hand plus the deposits landlords are holding.
    worth: i64,
    shops: usize,
    served: i64,
    second_batches: i32,
    me: bool,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    let leases = Lease::query()
        .filter(Lease::status.eq(LeaseStatus::Active))
        .get()
        .await?;
    let shops = Shop::query().get().await?;

    let mut rungs: Vec<Rung> = User::query()
        .get()
        .await?
        .into_iter()
        .map(|player| {
            let deposits: i64 = leases
                .iter()
                .filter(|lease| lease.user_id == player.id)
                .map(|lease| lease.deposit)
                .sum();
            let theirs = shops.iter().filter(|shop| shop.user_id == player.id);
            Rung {
                worth: player.cash + deposits,
                shops: theirs.clone().count(),
                served: theirs.map(|shop| shop.served).sum(),
                second_batches: player.second_batches,
                me: player.id == user.id,
                name: player.name,
            }
        })
        .collect();
    rungs.sort_by_key(|rung| std::cmp::Reverse(rung.worth));

    Ok(inertia::render(
        "Ladder/Index",
        props! { pins => city::pins(&user).await?, rungs },
    ))
}
