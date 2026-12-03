use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::config::sim::Sim;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::realtime::{WorldAssets, WorldFeed};
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_services(|app| {
            app.instance(WorldFeed::new());
            app.singleton(async |app| WorldAssets::build(app.config().section::<Sim>().seed()).await);
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, config| {
            if config.app.env.is_local() {
                routing.web(routes::web::local);
            }
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
