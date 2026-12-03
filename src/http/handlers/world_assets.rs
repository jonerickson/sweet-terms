use axum::body::Bytes;
use laravel::prelude::*;
use laravel::redis::{self, client::AsyncCommands};

use crate::realtime::{KEYFRAME_KEY, WorldAssets};

/// The city's static tables and its latest keyframe, as binary downloads.
pub async fn show(Params(asset): Params<String>, assets: Inject<WorldAssets>) -> laravel::Result<Response> {
    let bytes = match asset.as_str() {
        "city" => assets.city.clone(),
        "routing" => assets.routing.clone(),
        "skyline" => assets.skyline.clone(),
        "keyframe" => latest_keyframe().await?,
        _ => laravel::abort!(404),
    };

    Ok(Response::new(bytes)
        .with_header("content-type", "application/octet-stream")
        .with_header("cache-control", "no-store"))
}

async fn latest_keyframe() -> laravel::Result<Bytes> {
    let mut redis = redis::default_connection()?;
    let keyframe: Option<Vec<u8>> = AsyncCommands::get(&mut redis, KEYFRAME_KEY).await?;

    match keyframe {
        Some(keyframe) => Ok(keyframe.into()),
        None => laravel::abort!(503, "The city is not running. Start it with `sim:run`."),
    }
}
