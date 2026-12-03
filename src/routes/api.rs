use laravel::http::layer;
use laravel::http::middleware::Timeout;
use laravel::prelude::*;
use tower_http::compression::CompressionLayer;

use crate::http::handlers::{world_assets, world_metrics, world_socket};

pub fn routes(route: &mut Router) {
    route.get("/world/metrics", world_metrics::show);
    route
        .get("/world/{asset}", world_assets::show)
        .middleware(layer(CompressionLayer::new()));
    route
        .get("/world/socket", world_socket::show)
        .middleware(Timeout::none());
}
