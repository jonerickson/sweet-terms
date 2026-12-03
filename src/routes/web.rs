use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

use crate::http::handlers::{
    city, dev_session, guide, inbox, ladder, login, parcels, portfolio, session, social, spikes, welcome,
};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", login::show);
        route.get("/auth/{provider}/redirect", social::redirect);
        route.get("/auth/{provider}/callback", social::callback);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/city", city::show);
        route.get("/city/parcels/{parcel}", parcels::show);
        route.post("/city/parcels/{parcel}/negotiation", parcels::negotiation::store);
        route.delete("/city/parcels/{parcel}/negotiation", parcels::negotiation::destroy);
        route.post("/city/parcels/{parcel}/lease", parcels::lease::store);
        route.post("/city/parcels/{parcel}/shop", parcels::shop::store);
        route.put("/city/parcels/{parcel}/shop", parcels::shop::update);
        route.delete("/city/parcels/{parcel}/shop", parcels::shop::destroy);
        route.post("/city/parcels/{parcel}/renewal", parcels::renewal::store);
        route.post("/city/parcels/{parcel}/survey", parcels::survey::store);
        route.get("/portfolio", portfolio::show);
        route.get("/guide", guide::show);
        route.get("/ladder", ladder::index);
        route.get("/inbox", inbox::index);
        route.get("/spikes/{spike}", spikes::show);
        route.delete("/session", session::destroy);
    });

    route.fallback(async || laravel::abort(404));
}

/// Routes that only exist on a developer's own machine.
pub fn local(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.post("/dev/session", dev_session::store);
    });
}
