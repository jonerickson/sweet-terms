use axum::body::Bytes;
use axum::http::HeaderMap;
use laravel::prelude::*;
use laravel::redis::{self, client::AsyncCommands};

use crate::realtime::{KEYFRAME_KEY, WorldAssets};

/// The city's static tables and its latest keyframe, as binary downloads. A browser that already
/// holds a table is told so instead of being sent it again.
pub async fn show(
    Params(asset): Params<String>,
    assets: Inject<WorldAssets>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let table = match asset.as_str() {
        "city" => &assets.city,
        "routing" => &assets.routing,
        "skyline" => &assets.skyline,
        "keyframe" => return Ok(binary(latest_keyframe().await?).with_header("cache-control", "no-store")),
        _ => laravel::abort!(404),
    };
    let sent = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());

    let response = if sent("if-none-match") == Some(&table.etag) {
        Response::new(Bytes::new()).with_status(304)
    } else if sent("accept-encoding").is_some_and(|encodings| encodings.contains("gzip")) {
        binary(table.gzipped.clone()).with_header("content-encoding", "gzip")
    } else {
        binary(table.raw.clone())
    };

    // Kept by the browser but checked each time: a deploy that changes the city changes the tag.
    Ok(response
        .with_header("cache-control", "private, no-cache")
        .with_header("etag", table.etag.as_str())
        .with_header("vary", "accept-encoding"))
}

fn binary(bytes: Bytes) -> Response {
    Response::new(bytes).with_header("content-type", "application/octet-stream")
}

async fn latest_keyframe() -> laravel::Result<Bytes> {
    let mut redis = redis::default_connection()?;
    let keyframe: Option<Vec<u8>> = AsyncCommands::get(&mut redis, KEYFRAME_KEY).await?;

    match keyframe {
        Some(keyframe) => Ok(keyframe.into()),
        None => laravel::abort!(503, "The city is not running. Start it with `sim:run`."),
    }
}
