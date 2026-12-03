use laravel::http::layer;
use laravel::http::middleware::Timeout;
use laravel::prelude::*;
use serde_json::json;
use tower_http::compression::CompressionLayer;

use crate::http::handlers::{world_assets, world_metrics, world_socket};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/world/metrics", world_metrics::show);
    route
        .get("/world/{asset}", world_assets::show)
        .middleware(layer(CompressionLayer::new()));
    route
        .get("/world/socket", world_socket::show)
        .middleware(Timeout::none());
}
