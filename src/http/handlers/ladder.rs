use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use serde::Serialize;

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
    let mut deposits: HashMap<i64, i64> = HashMap::new();
    let leases = Lease::query()
        .filter(Lease::status.eq(LeaseStatus::Active))
        .get()
        .await?;
    for lease in leases {
        *deposits.entry(lease.user_id).or_default() += lease.deposit;
    }
    let mut trade: HashMap<i64, (usize, i64)> = HashMap::new();
    for shop in Shop::query().get().await? {
        let (shops, served) = trade.entry(shop.user_id).or_default();
        *shops += 1;
        *served += shop.served;
    }

    let mut rungs: Vec<Rung> = User::query()
        .get()
        .await?
        .into_iter()
        .map(|player| {
            let (shops, served) = trade.get(&player.id).copied().unwrap_or_default();
            Rung {
                worth: player.cash + deposits.get(&player.id).copied().unwrap_or_default(),
                shops,
                served,
                second_batches: player.second_batches,
                me: player.id == user.id,
                name: player.name,
            }
        })
        .collect();
    rungs.sort_by_key(|rung| std::cmp::Reverse(rung.worth));

    Ok(inertia::render("Ladder/Index", props! { rungs }))
}
