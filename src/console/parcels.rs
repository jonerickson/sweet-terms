use city_sim::{City, CityConfig, Skyline};
use laravel::config::Section;
use laravel::console::{Console, command};
use laravel::task;

use crate::config::sim::Sim;
use crate::models::Parcel;

/// Record everything in the city that can be leased in the database.
#[command("parcels:survey")]
async fn survey(sim: Section<Sim>, console: &mut Console) -> laravel::Result<()> {
    let seed = sim.seed();
    let skyline = task::spawn_blocking(move || Skyline::generate(&City::generate(CityConfig::crumbtown(seed)))).await?;

    let surveyed = Parcel::survey(seed, &skyline).await?;
    console.info(format!("Surveyed {surveyed} parcels."));

    Ok(())
}
