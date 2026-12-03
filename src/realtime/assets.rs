use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;

use axum::body::Bytes;
use city_sim::{City, CityConfig, Routing, Skyline};
use flate2::Compression;
use flate2::write::GzEncoder;
use laravel::task;

/// One of the city's static tables, as browsers download it. It is megabytes long and never
/// changes while the process runs, so it is compressed and fingerprinted once.
pub struct Table {
    pub raw: Bytes,
    pub gzipped: Bytes,
    pub etag: String,
}

impl Table {
    fn new(raw: Vec<u8>) -> std::io::Result<Self> {
        let mut gzip = GzEncoder::new(Vec::with_capacity(raw.len() / 4), Compression::default());
        gzip.write_all(&raw)?;
        let mut hasher = DefaultHasher::new();
        raw.hash(&mut hasher);

        Ok(Self {
            gzipped: gzip.finish()?.into(),
            etag: format!("\"{:016x}\"", hasher.finish()),
            raw: raw.into(),
        })
    }
}

/// The city's static tables. All are derived from the seed alone, so every web process builds
/// identical copies without asking the simulation.
pub struct WorldAssets {
    pub city: Table,
    pub routing: Table,
    pub skyline: Table,
}

impl WorldAssets {
    pub async fn build(seed: u64) -> laravel::Result<Self> {
        let assets = task::spawn_blocking(move || {
            let city = City::generate(CityConfig::crumbtown(seed));
            let routing = Routing::build(&city);

            std::io::Result::Ok(Self {
                skyline: Table::new(Skyline::generate(&city).to_bytes())?,
                routing: Table::new(routing.as_bytes().to_vec())?,
                city: Table::new(city.to_bytes())?,
            })
        })
        .await??;

        Ok(assets)
    }
}
