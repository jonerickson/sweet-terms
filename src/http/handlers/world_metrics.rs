use laravel::prelude::*;
use laravel::redis::{self, client::AsyncCommands};
use serde_json::{Value, json};

use crate::realtime::{METRICS_KEY, WorldFeed};

/// How hard the simulation is working, in its own words. `sim` is null while none is running.
pub async fn show(feed: Inject<WorldFeed>) -> laravel::Result<Json<Value>> {
    let mut redis = redis::default_connection()?;
    let metrics: Option<String> = AsyncCommands::get(&mut redis, METRICS_KEY).await?;
    let sim = metrics.and_then(|metrics| serde_json::from_str::<Value>(&metrics).ok());

    Ok(Json(json!({ "sim": sim, "watching": feed.watching() })))
}
