use laravel::http::middleware::Timeout;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::world_socket;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route
        .get("/world/socket", world_socket::show)
        .middleware(Timeout::none());
}
