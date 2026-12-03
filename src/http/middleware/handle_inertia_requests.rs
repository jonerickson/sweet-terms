use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::actions::notes;
use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let player: Option<User> = request.user().await?;
        let urgent = match &player {
            Some(player) => notes::for_player(player)
                .await?
                .iter()
                .filter(|note| note.urgent)
                .count(),
            None => 0,
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            player => player.map(|player| serde_json::json!({
                "name": player.name,
                "cash": player.cash,
                "days_in_the_red": player.days_in_the_red,
                "urgent": urgent,
            })),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
