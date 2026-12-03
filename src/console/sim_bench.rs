//! Measuring the simulation and exporting it for the browser spikes, away from the live city.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use city_sim::shops::Shop;
use city_sim::world::TICKS_PER_DAY;
use city_sim::{City, CityConfig, Routing, World, protocol, replay};
use laravel::console::{Console, command};

use crate::actions::shops;

/// Measure the city simulation: world generation, routing, and tick times.
#[command("sim:bench")]
async fn bench(
    /// How many citizens to simulate.
    #[arg(long, default_value_t = 1_000_000)]
    agents: u32,
    /// How many ticks to measure, after warming up.
    #[arg(long, default_value_t = 1_000)]
    ticks: u32,
    /// Ticks to run first, so that citizens have left home and are spread across the city.
    #[arg(long, default_value_t = 700)]
    warmup: u32,
    #[arg(long, default_value_t = 1)] seed: u64,
    /// Open an independent shop in some of the city's parcels, and report how many customers they draw.
    #[arg(long)]
    shops: bool,
    /// With `--shops`, trade from the shops in the database instead, and report each player's own.
    #[arg(long)]
    live: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let started = Instant::now();
    let city = City::generate(CityConfig::crumbtown(seed));
    let city_time = started.elapsed();

    let started = Instant::now();
    let routing = Routing::build(&city);
    let routing_time = started.elapsed();

    console.line(format!(
        "city     {} intersections, {} streets in {:.1?}",
        city.nodes.len(),
        city.edges.len() / 2,
        city_time
    ));
    console.line(format!(
        "routing  {:.1} MB table in {:.1?}",
        routing.as_bytes().len() as f64 / 1e6,
        routing_time
    ));

    let (mut trading, tiers) = if shops {
        independents(&city, seed)
    } else {
        Default::default()
    };
    let mut players: Vec<(u16, [u64; 4])> = Vec::new();
    if shops && live {
        trading = shops::trading(seed).await?;
        let theirs = crate::models::Shop::query().get().await?;
        players = theirs.iter().map(|shop| (shop.parcel_number as u16, [0; 4])).collect();
    }
    let mut world = World::new(city, routing, agents, seed as u32);
    world.set_shops(trading);
    let mut departs = Vec::new();
    let mut served = [0u64; 4];
    let mut by_tier = [0u64; 3];
    for _ in 0..warmup {
        world.step(&mut departs);
    }

    world.market.take_visits();

    let mut tick_times = Vec::with_capacity(ticks as usize);
    let (mut steps, mut departures, mut bytes) = (0u64, 0u64, 0u64);
    let mut encoding = Duration::ZERO;
    for tick in 0..ticks {
        // With shops open the run is spread over a whole day, an hour at a time, so every hour's
        // trade is sampled. A run of `TICKS_PER_DAY` is simply a day.
        let slice = (ticks / 24).max(1);
        if shops && tick.is_multiple_of(slice) && tick / slice < 24 {
            world = world.at_time_of_day(TICKS_PER_DAY / 24 * (tick / slice));
        }
        let part = city_sim::shops::daypart(world.time_of_day());
        let started = Instant::now();
        world.step(&mut departs);
        tick_times.push(started.elapsed());
        for (parcel, visits) in world.market.take_visits() {
            served[part] += u64::from(visits);
            if let Some((_, counted)) = players.iter_mut().find(|(number, _)| *number == parcel) {
                counted[part] += u64::from(visits);
            }
            by_tier[tiers[usize::from(parcel)] as usize] += u64::from(visits);
        }

        let started = Instant::now();
        bytes += protocol::tick_frame(0, world.tick(), &departs).len() as u64;
        encoding += started.elapsed();

        steps += world.walking() as u64;
        departures += departs.len() as u64;
    }

    tick_times.sort_unstable();
    let total: Duration = tick_times.iter().sum();
    let percentile = |fraction: f64| tick_times[((tick_times.len() - 1) as f64 * fraction) as usize];
    let ticks = f64::from(ticks);

    console.line(format!(
        "citizens {} ({:.0}% walking on average)",
        agents,
        steps as f64 / ticks / f64::from(agents.max(1)) * 100.0
    ));
    console.line(format!(
        "tick     p50 {:.2?}  p99 {:.2?}  max {:.2?}  ({:.0}x real time at 10 Hz)",
        percentile(0.5),
        percentile(0.99),
        percentile(1.0),
        ticks * 0.1 / total.as_secs_f64()
    ));
    console.line(format!(
        "moves    {:.1} million citizen-steps per second",
        steps as f64 / total.as_secs_f64() / 1e6
    ));
    console.line(format!(
        "network  {:.0} departures and {:.1} KB per tick ({:.0} kbps at 10 Hz), encoded in {:.2?} per tick",
        departures as f64 / ticks,
        bytes as f64 / ticks / 1e3,
        bytes as f64 / ticks * 8.0 * 10.0 / 1e3,
        encoding.div_f64(ticks)
    ));
    if shops {
        let open = world.market.shops().len().max(1) as f64;
        let per_day = served.iter().sum::<u64>() as f64 / ticks * f64::from(TICKS_PER_DAY);
        console.line(format!(
            "shops    {} open; {:.0} customers each a day, or {:.0} per million citizens (in the morning, at midday, in the evening, at night: {:?})",
            world.market.shops().len(),
            per_day / open,
            per_day / open / f64::from(agents.max(1)) * 1e6,
            served
        ));
        let mut open_in = [0u64; 3];
        for shop in world.market.shops() {
            open_in[tiers[usize::from(shop.parcel)] as usize] += 1;
        }
        let each = |tier: usize| by_tier[tier] as f64 / ticks * f64::from(TICKS_PER_DAY) / open_in[tier].max(1) as f64;
        console.line(format!(
            "         by tier, customers each a day: side street {:.0} ({} shops), main street {:.0} ({}), market square {:.0} ({})",
            each(0), open_in[0], each(1), open_in[1], each(2), open_in[2]
        ));
    }
    for (parcel, counted) in players {
        let a_day = |customers: u64| customers as f64 / ticks * f64::from(TICKS_PER_DAY);
        console.line(format!(
            "         parcel {parcel}: {:.0} customers a day (in the morning, at midday, in the evening, at night: {:.0?})",
            a_day(counted.iter().sum()),
            counted.map(a_day)
        ));
    }
    console.line(format!("checksum {:016x}", world.checksum()));

    Ok(())
}

/// An independent in some of the city's parcels, as `sim:run` opens them in a city nobody has
/// leased, and the tier of every parcel.
fn independents(city: &City, seed: u64) -> (Vec<Shop>, Vec<city_sim::skyline::Tier>) {
    let skyline = city_sim::Skyline::generate(city);
    let tiers = skyline.parcels.iter().map(|parcel| parcel.tier).collect();
    let shops = skyline
        .parcels
        .iter()
        .zip(0u32..)
        .filter_map(|(parcel, number)| {
            let (concept, price) = shops::independent(seed, number, parcel.kind.into())?;
            Some(Shop {
                parcel: number as u16,
                door: parcel.door,
                concept,
                price,
                hours: city_sim::shops::ALL_HOURS,
            })
        })
        .collect();

    (shops, tiers)
}

/// Write the city, its routing table, and a recorded replay for browsers to play without a server.
#[command("sim:export")]
async fn export(
    /// Directory to write `city.bin`, `routing.bin`, and `replay.bin` into.
    #[arg(long, default_value = "public/world")]
    out: PathBuf,
    #[arg(long, default_value_t = 100_000)] agents: u32,
    /// Ticks to record; 3,000 is five minutes of city life.
    #[arg(long, default_value_t = 3_000)]
    ticks: u32,
    #[arg(long, default_value_t = 1)] seed: u64,
    console: &mut Console,
) -> laravel::Result<()> {
    let city = City::generate(CityConfig::crumbtown(seed));
    let routing = Routing::build(&city);
    let city_pack = city.to_bytes();
    let routing_table = routing.as_bytes().to_vec();

    let mut world = World::new(city, routing, agents, seed as u32);
    let recording = replay::record(&mut world, seed as u32, ticks);

    tokio::fs::create_dir_all(&out).await?;
    for (name, bytes) in [
        ("city.bin", &city_pack),
        ("routing.bin", &routing_table),
        ("replay.bin", &recording),
    ] {
        tokio::fs::write(out.join(name), bytes).await?;
        console.line(format!("{name:<12} {:>8.1} KB", bytes.len() as f64 / 1e3));
    }
    console.line(format!("checksum     {:016x}", world.checksum()));

    Ok(())
}
