use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use city_sim::shops::Shop;
use city_sim::world::{TICKS_PER_DAY, TICKS_PER_SECOND};
use city_sim::{City, CityConfig, Routing, World, protocol};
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
    /// Time to look again at which shops are trading.
    Restock,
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
    // The database and the disk are slower than a tick, so their work has a queue of its own
    // and never holds up the frames behind it.
    let (chores, queued) = mpsc::channel(16);
    let keeping = task::spawn(keep_the_books(queued, restock, seed));

    let mut failure = None;
    let mut leading = true;
    while leading && failure.is_none() && !chores.is_closed() {
        let message = task::select! {
            message = inbox.recv() => message,
            _ = shutdown.wait() => None,
        };
        let Some(message) = message else { break };
        match deliver(message, &mut redis, &leader, &chores, console).await {
            Ok(still_leading) => leading = still_leading,
            Err(error) => failure = Some(error),
        }
    }

    // The simulation thread hands over its last counts and one last snapshot as it stops. They
    // are saved even after a failure, which is reported once the city has been put away.
    stop.store(true, Ordering::Relaxed);
    while let Some(message) = inbox.recv().await {
        if leading && let Err(error) = deliver(message, &mut redis, &leader, &chores, console).await {
            failure = failure.or(Some(error));
        }
    }
    let _ = ticking.join();
    drop(chores);
    if let Err(error) = keeping.await? {
        failure = failure.or(Some(error));
    }
    if leading {
        redis::del(LEADER_KEY).await?;
    }
    console.info("Crumbtown is closed.");

    failure.map_or(Ok(()), Err)
}

/// Publish one message from the simulation thread, or queue it for the books. Returns whether
/// this simulation still leads.
async fn deliver(
    message: Outbound,
    redis: &mut redis::Connection,
    leader: &str,
    chores: &mpsc::Sender<Outbound>,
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
        Outbound::Metrics(metrics) => {
            // Left to expire, so that a simulation that has stopped is not still reported as working.
            let () = AsyncCommands::set_ex(redis, METRICS_KEY, metrics, METRICS_SECONDS).await?;
        }
        Outbound::Report { tick, walking, slowest } => {
            console.line(format!(
                "tick {tick:>8}  walking {walking:>8}  slowest tick {slowest:.2?}"
            ));
            let _ = chores.send(Outbound::Restock).await;
        }
        // The queue only closes when the books have failed, which ends the run and is reported then.
        chore => drop(chores.send(chore).await),
    }
    Ok(true)
}

/// Write down what the simulation counted, save the city, and tell it which shops are trading.
/// Stops at the first failure: a table that is missing will not appear by trying again.
async fn keep_the_books(
    mut chores: mpsc::Receiver<Outbound>,
    restock: std::sync::mpsc::Sender<Vec<Shop>>,
    seed: u64,
) -> laravel::Result<()> {
    while let Some(chore) = chores.recv().await {
        match chore {
            Outbound::Snapshot(snapshot) => {
                // Written beside the last one and swapped in, so a crash mid-write cannot leave half a city.
                let draft = format!("{SNAPSHOT_PATH}.next");
                storage::put(&draft, snapshot).await?;
                storage::move_to(&draft, SNAPSHOT_PATH).await?;
            }
            Outbound::Visits(visits) => shops::bank_visits(&visits).await?,
            Outbound::Passers(passers) => figures::count_passers(&passers).await?,
            // Shops that have opened, closed or repriced.
            Outbound::Restock => {
                let _ = restock.send(shops::trading(seed).await?);
            }
            _ => {}
        }
    }
    Ok(())
}

/// Only one simulation may publish. A predecessor that is shutting down, or one that died and whose
/// claim has yet to lapse, is waited for; one that stays alive is not displaced.
async fn take_the_lead(epoch: i64, console: &mut Console) -> laravel::Result<bool> {
    for attempt in 0..=LEADERSHIP_SECONDS + 5 {
        // Claimed and given its lifetime in one command: a claim that never lapsed would lock
        // every later simulation out.
        let claimed: Option<String> = redis::client::cmd("SET")
            .arg(LEADER_KEY)
            .arg(epoch)
            .arg("NX")
            .arg("EX")
            .arg(LEADERSHIP_SECONDS)
            .query_async(&mut redis::default_connection()?)
            .await?;
        if claimed.is_some() {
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
