//! The authoritative city simulation: pure, deterministic, and free of framework or I/O dependencies.
//!
//! All simulation state is integer-only so that the server, a browser mirror, and a GPU shader
//! can step the same citizens and agree bit-for-bit.

pub mod city;
pub mod keyframe;
pub mod mirror;
pub mod protocol;
pub mod replay;
pub mod rng;
pub mod routing;
pub mod shops;
pub mod skyline;
pub mod snapshot;
pub mod world;

pub use city::{City, CityConfig};
pub use routing::Routing;
pub use skyline::Skyline;
pub use world::{Depart, World};
