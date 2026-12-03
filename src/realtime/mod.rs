//! The live city's path from the simulation process to browsers.
//!
//! `sim:run` owns the world and publishes each tick through Redis; every web process relays those
//! frames to its sockets. This module is the only place that depends on that transport.

mod assets;
mod feed;

pub use assets::WorldAssets;
pub use feed::{Joined, WorldFeed};

pub const TICK_CHANNEL: &str = "world:tick";
pub const KEYFRAME_KEY: &str = "world:keyframe";
pub const EPOCH_KEY: &str = "world:epoch";
/// Held by the one simulation allowed to publish; its value is that simulation's epoch.
pub const LEADER_KEY: &str = "world:leader";
/// What the simulation last said about how hard it is working, as JSON. It lapses if the simulation stops.
pub const METRICS_KEY: &str = "world:metrics";
pub const METRICS_SECONDS: u64 = 5;
