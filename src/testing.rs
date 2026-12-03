use laravel::Application;
use laravel::foundation::ApplicationBuilder;

use crate::actions::leasing;
use crate::models::{Parcel, User};
use crate::support::negotiation::{Escalation, Terms};

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}

/// Two years at a rent, with nothing given away: the plainest thing a tenant can offer.
pub fn terms(rent: i64) -> Terms {
    Terms {
        years: 2,
        rent,
        escalation: Escalation::Fixed,
        free_days: 0,
        allowance: 0,
        renewal: false,
    }
}

/// A new player holding a new parcel on its landlord's asking terms.
pub async fn tenant() -> laravel::Result<(User, Parcel)> {
    let user = User::factory().create().await?;
    let parcel = Parcel::factory().create().await?;
    leasing::sign(&user, &parcel)
        .await?
        .expect("a new player can afford a new parcel");

    Ok((user, parcel))
}
