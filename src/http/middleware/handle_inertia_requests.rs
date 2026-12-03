use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::actions::notes;
use crate::http::handlers::city;
use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let player: Option<User> = request.user().await?;
        let urgent = match &player {
            Some(player) => notes::urgent(player).await?,
            None => 0,
        };

        let session = request.session().ok();
        let stale = session.is_some_and(|session| session.get::<bool>(city::PINS_STALE).is_some());
        let pins = player.clone().map(|player| {
            inertia::once(async move || city::pins(&player).await)
                .until(1.minutes())
                .fresh_if(stale)
        });

        Ok(props! {
            name => laravel::config().app.name.clone(),
            if let Some(pins) = pins {
                pins => pins,
            },
            player => player.map(|player| serde_json::json!({
                "name": player.name,
                "cash": player.cash,
                "days_in_the_red": player.days_in_the_red,
                "urgent": urgent,
            })),
            status => session.and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
