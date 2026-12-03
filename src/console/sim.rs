use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use city_sim::shops::Shop;
use city_sim::world::{TICKS_PER_DAY, TICKS_PER_SECOND};
use city_sim::{City, CityConfig, Routing, World, protocol, replay};
use cpu_time::ProcessTime;
use laravel::config::Section;
use laravel::console::{Console, command};
use laravel::prelude::*;
use laravel::redis::{self, client::AsyncCommands};
use laravel::storage;
use laravel::task;
use tokio::sync::mpsc;

use crate::actions::{figures, shops};
use crate::config::sim::Sim;
use crate::realtime::{EPOCH_KEY, KEYFRAME_KEY, LEADER_KEY, METRICS_KEY, METRICS_SECONDS, TICK_CHANNEL};

const TICK: Duration = Duration::from_millis(1_000 / TICKS_PER_SECOND as u64);
/// A web process can only serve joins from keyframes newer than its own start, so this is also the
/// longest a client waits to join one that has just booted.
const KEYFRAME_EVERY_TICKS: u32 = 20;
const REPORT_EVERY_TICKS: u32 = 100;
/// How often the customers counted through shop doors are written to the database.
const BANK_VISITS_EVERY_TICKS: u32 = 15 * TICKS_PER_SECOND;
const COUNT_PASSERS_EVERY_TICKS: u32 = 120 * TICKS_PER_SECOND;
/// A simulation that dies without saying so stops blocking its successor after this long.
const LEADERSHIP_SECONDS: i64 = 30;
/// Where the city is saved, so that a restart or a deploy resumes it instead of starting over.
const SNAPSHOT_PATH: &str = "world/snapshot.bin";
const SNAPSHOT_EVERY_TICKS: u32 = 60 * TICKS_PER_SECOND;
const SNAPSHOT_LIMIT_BYTES: u64 = 512 * 1024 * 1024;

enum Outbound {
    Tick(Vec<u8>),
    Keyframe(Vec<u8>),
    Snapshot(Vec<u8>),
    /// Customers served since the last of these, by parcel.
    Visits(Vec<(u16, u32)>),
    /// Citizens who walked through each intersection since the last of these.
    Passers(Vec<u32>),
    Report {
        tick: u32,
        walking: usize,
        slowest: Duration,
    },
    /// What the last second cost, as JSON for `/api/world/metrics`.
    Metrics(String),
}

/// The simulation thread's work over one second.
#[derive(Default)]
struct Second {
    stepping: Duration,
    slowest: Duration,
    wire_bytes: usize,
    departures: usize,
}

/// Run the living city: step every citizen ten times a second and publish each tick to the web processes.
#[command("sim:run", long_running)]
async fn run(sim: Section<Sim>, console: &mut Console) -> laravel::Result<()> {
    let shutdown = console.trap_shutdown()?;
    let (seed, agents) = (sim.seed(), sim.agents());
    let time_of_day = time_of_day_now(&sim.timezone)?;

    let mut redis = redis::default_connection()?;
    let epoch: i64 = AsyncCommands::incr(&mut redis, EPOCH_KEY, 1).await?;
    if !take_the_lead(epoch, console).await? {
        console.error("Another simulation is already running this city.");
        return Ok(());
    }
    let leader = epoch.to_string();
    let epoch = epoch as u16;

    let saved = if storage::exists(SNAPSHOT_PATH).await? {
        Some(storage::get_with_limit(SNAPSHOT_PATH, SNAPSHOT_LIMIT_BYTES).await?)
    } else {
        None
    };
    let trading = shops::trading(seed).await?;
    let open_shops = trading.len();
    let world = task::spawn_blocking(move || {
        let city = City::generate(CityConfig::crumbtown(seed));
        let routing = Routing::build(&city);
        // A snapshot of a different city or population is left behind rather than forced to fit.
        let mut world = saved
            .and_then(|bytes| World::restore(city.clone(), routing.clone(), bytes.as_ref()).ok())
            .filter(|world| world.population() == agents as usize)
            .unwrap_or_else(|| World::new(city, routing, agents, seed as u32))
            .at_time_of_day(time_of_day);
        world.set_shops(trading);
        world
    })
    .await?;

    let origin = if world.tick() == 0 {
        "is open".to_owned()
    } else {
        format!("resumes at tick {}", world.tick())
    };
    console.info(format!(
        "Crumbtown {origin}: {agents} citizens, {open_shops} shops, seed {seed}, epoch {epoch}."
    ));

    let (outbound, mut inbox) = mpsc::channel(64);
    let stop = Arc::new(AtomicBool::new(false));
    let (restock, shop_changes) = std::sync::mpsc::channel();
    let ticking = std::thread::spawn({
        let stop = Arc::clone(&stop);
        move || tick_until_stopped(world, epoch, &outbound, &shop_changes, &stop)
    });

    let mut leading = true;
    while leading {
        let message = task::select! {
            message = inbox.recv() => message,
            _ = shutdown.wait() => None,
        };
        let Some(message) = message else { break };
        // Every report is also the moment to look for shops that have opened, closed or repriced.
        if matches!(message, Outbound::Report { .. }) {
            let _ = restock.send(shops::trading(seed).await?);
        }
        leading = deliver(message, &mut redis, &leader, console).await?;
    }

    // The simulation thread hands over one last snapshot as it stops.
    stop.store(true, Ordering::Relaxed);
    while let Some(message) = inbox.recv().await {
        if leading {
            leading = deliver(message, &mut redis, &leader, console).await?;
        }
    }
    let _ = ticking.join();
    if leading {
        redis::del(LEADER_KEY).await?;
    }
    console.info("Crumbtown is closed.");

    Ok(())
}

/// Publish one message from the simulation thread. Returns whether this simulation still leads.
async fn deliver(
    message: Outbound,
    redis: &mut redis::Connection,
    leader: &str,
    console: &mut Console,
) -> laravel::Result<bool> {
    match message {
        Outbound::Tick(frame) => {
            let _: i64 = AsyncCommands::publish(redis, TICK_CHANNEL, frame).await?;
        }
        Outbound::Keyframe(keyframe) => {
            if redis::get(LEADER_KEY).await?.as_deref() != Some(leader) {
                console.error("Another simulation has taken over this city.");
                return Ok(false);
            }
            redis::expire(LEADER_KEY, LEADERSHIP_SECONDS.seconds()).await?;
            let () = AsyncCommands::set(redis, KEYFRAME_KEY, keyframe).await?;
        }
        Outbound::Snapshot(snapshot) => {
            // Written beside the last one and swapped in, so a crash mid-write cannot leave half a city.
            let draft = format!("{SNAPSHOT_PATH}.next");
            storage::put(&draft, snapshot).await?;
            storage::move_to(&draft, SNAPSHOT_PATH).await?;
        }
        Outbound::Visits(visits) => shops::bank_visits(&visits).await?,
        Outbound::Passers(passers) => figures::count_passers(&passers).await?,
        Outbound::Metrics(metrics) => {
            // Left to expire, so that a simulation that has stopped is not still reported as working.
            let () = AsyncCommands::set_ex(redis, METRICS_KEY, metrics, METRICS_SECONDS).await?;
        }
        Outbound::Report { tick, walking, slowest } => {
            console.line(format!(
                "tick {tick:>8}  walking {walking:>8}  slowest tick {slowest:.2?}"
            ));
        }
    }
    Ok(true)
}

/// Only one simulation may publish. A predecessor that is shutting down, or one that died and whose
/// claim has yet to lapse, is waited for; one that stays alive is not displaced.
async fn take_the_lead(epoch: i64, console: &mut Console) -> laravel::Result<bool> {
    for attempt in 0..=LEADERSHIP_SECONDS + 5 {
        if redis::set_nx(LEADER_KEY, epoch).await? {
            redis::expire(LEADER_KEY, LEADERSHIP_SECONDS.seconds()).await?;
            return Ok(true);
        }
        if attempt == 0 {
            console.line("Waiting for the running simulation to stop…");
        }
        task::sleep(1.seconds()).await;
    }
    Ok(false)
}

/// The city's day is the real day in its own time zone.
fn time_of_day_now(timezone: &str) -> laravel::Result<u32> {
    let now = laravel::now().in_tz(timezone)?;
    let seconds = i64::from(now.hour()) * 3_600 + i64::from(now.minute()) * 60 + i64::from(now.second());
    Ok((seconds * i64::from(TICKS_PER_SECOND)) as u32 % TICKS_PER_DAY)
}

/// The simulation's own thread: ticks land on absolute deadlines, so a slow tick never shifts later ones.
fn tick_until_stopped(
    mut world: World,
    epoch: u16,
    outbound: &mpsc::Sender<Outbound>,
    shop_changes: &std::sync::mpsc::Receiver<Vec<Shop>>,
    stop: &AtomicBool,
) {
    let mut departs = Vec::new();
    let mut slowest = Duration::ZERO;
    let mut second = Second::default();
    let mut slowest_each_second = VecDeque::with_capacity(60);
    let opened = Instant::now();
    let mut cpu_spent = ProcessTime::try_now().ok();
    let mut cpu_read_at = Instant::now();
    let mut deadline = Instant::now();

    // Replaces the last run's keyframe at once, so nobody joins a city that no longer exists.
    if outbound
        .blocking_send(Outbound::Keyframe(world.keyframe(epoch)))
        .is_err()
    {
        return;
    }

    while !stop.load(Ordering::Relaxed) {
        let started = Instant::now();
        world.step(&mut departs);
        let frame = protocol::tick_frame(epoch, world.tick(), &departs);
        let took = started.elapsed();
        slowest = slowest.max(took);
        second.stepping += took;
        second.slowest = second.slowest.max(took);
        second.wire_bytes += frame.len();
        second.departures += departs.len();

        let mut messages = vec![Outbound::Tick(frame)];
        let restocked = shop_changes
            .try_iter()
            .last()
            .filter(|shops| shops != world.market.shops());
        if restocked.is_some() || world.tick().is_multiple_of(BANK_VISITS_EVERY_TICKS) {
            messages.push(Outbound::Visits(world.market.take_visits()));
        }
        if let Some(shops) = restocked {
            world.set_shops(shops);
        }
        if world.tick().is_multiple_of(COUNT_PASSERS_EVERY_TICKS) {
            messages.push(Outbound::Passers(world.take_passers()));
        }
        if world.tick().is_multiple_of(KEYFRAME_EVERY_TICKS) {
            messages.push(Outbound::Keyframe(world.keyframe(epoch)));
        }
        if world.tick().is_multiple_of(SNAPSHOT_EVERY_TICKS) {
            messages.push(Outbound::Snapshot(world.snapshot()));
        }
        if world.tick().is_multiple_of(TICKS_PER_SECOND) {
            if slowest_each_second.len() == 60 {
                slowest_each_second.pop_front();
            }
            slowest_each_second.push_back(second.slowest);
            let worst_of_the_minute = slowest_each_second.iter().max().copied().unwrap_or_default();

            // Every thread of this process: the stepping, and the publishing and saving around it.
            let cpu_now = ProcessTime::try_now().ok();
            let cores = cpu_spent.zip(cpu_now).map(|(before, now)| {
                now.duration_since(before).as_secs_f64() / cpu_read_at.elapsed().as_secs_f64().max(0.001)
            });
            cpu_spent = cpu_now;
            cpu_read_at = Instant::now();

            let metrics = serde_json::json!({
                "tick": world.tick(),
                "citizens": world.population(),
                "walking": world.walking(),
                "shops": world.market.shops().len(),
                "step_micros": (second.stepping / TICKS_PER_SECOND).as_micros() as u64,
                "worst_micros": worst_of_the_minute.as_micros() as u64,
                "cores": cores,
                "memory_bytes": memory_stats::memory_stats().map(|memory| memory.physical_mem),
                "optimised": !cfg!(debug_assertions),
                "wire_bytes": second.wire_bytes,
                "departures": second.departures,
                "up_seconds": opened.elapsed().as_secs(),
            });
            messages.push(Outbound::Metrics(metrics.to_string()));
            second = Second::default();
        }
        if world.tick().is_multiple_of(REPORT_EVERY_TICKS) {
            let report = Outbound::Report {
                tick: world.tick(),
                walking: world.walking(),
                slowest,
            };
            messages.push(report);
            slowest = Duration::ZERO;
        }
        for message in messages {
            if outbound.blocking_send(message).is_err() {
                return;
            }
        }

        deadline += TICK;
        let now = Instant::now();
        if deadline > now {
            std::thread::sleep(deadline - now);
        } else if now - deadline > Duration::from_secs(1) {
            // Far behind, as after the machine slept: resume from now instead of sprinting to catch up...
            deadline = now;
        }
    }

    let _ = outbound.blocking_send(Outbound::Visits(world.market.take_visits()));
    let _ = outbound.blocking_send(Outbound::Passers(world.take_passers()));
    let _ = outbound.blocking_send(Outbound::Snapshot(world.snapshot()));
}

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
