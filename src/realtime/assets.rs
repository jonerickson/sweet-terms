use axum::body::Bytes;
use city_sim::{City, CityConfig, Routing, Skyline};
use laravel::task;

/// The city's static tables as browsers download them. All are derived from the seed alone, so
/// every web process builds identical copies without asking the simulation.
pub struct WorldAssets {
    pub city: Bytes,
    pub routing: Bytes,
    pub skyline: Bytes,
}

impl WorldAssets {
    pub async fn build(seed: u64) -> laravel::Result<Self> {
        let assets = task::spawn_blocking(move || {
            let city = City::generate(CityConfig::crumbtown(seed));
            let routing = Routing::build(&city);

            Self {
                city: city.to_bytes().into(),
                routing: routing.as_bytes().to_vec().into(),
                skyline: Skyline::generate(&city).to_bytes().into(),
            }
        })
        .await?;

        Ok(assets)
    }
}
