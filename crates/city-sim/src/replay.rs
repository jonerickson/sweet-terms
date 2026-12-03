//! A recorded stretch of city life: where everyone started, every tick frame, and where everyone
//! ended up. Browsers play it without a server, and use the ending to prove their own stepping
//! matches this crate's.
//!
//! Layout, little-endian: `"RPLY"`, version `u16`, two zero bytes, population `u32`, tick count
//! `u32`, seed `u32`; each citizen's starting intersection as `u16`; each tick frame prefixed by
//! its length as `u32`; then the final state, edge, offset, destination, and speed columns.

use crate::protocol;
use crate::world::World;

const MAGIC: &[u8; 4] = b"RPLY";
const VERSION: u16 = 1;

/// Run a freshly created world for `ticks` and record it.
///
/// # Panics
///
/// Panics when the world has already been stepped, because a replay starts with everyone idle.
pub fn record(world: &mut World, seed: u32, ticks: u32) -> Vec<u8> {
    assert_eq!(
        world.tick(),
        0,
        "a replay starts from a world that has not been stepped"
    );

    let population = u32::try_from(world.population()).expect("citizens are indexed by u32");
    let mut bytes = Vec::new();
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&VERSION.to_le_bytes());
    bytes.extend_from_slice(&[0; 2]);
    bytes.extend_from_slice(&population.to_le_bytes());
    bytes.extend_from_slice(&ticks.to_le_bytes());
    bytes.extend_from_slice(&seed.to_le_bytes());
    extend_u16s(&mut bytes, &world.agents.home);

    let mut departs = Vec::new();
    for _ in 0..ticks {
        world.step(&mut departs);
        let frame = protocol::tick_frame(0, world.tick(), &departs);
        bytes.extend_from_slice(&(frame.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&frame);
    }

    bytes.extend_from_slice(&world.agents.state);
    extend_u16s(&mut bytes, &world.agents.edge);
    extend_u16s(&mut bytes, &world.agents.offset);
    extend_u16s(&mut bytes, &world.agents.dest);
    bytes.extend_from_slice(&world.agents.speed);
    bytes
}

fn extend_u16s(bytes: &mut Vec<u8>, values: &[u16]) {
    bytes.extend(values.iter().flat_map(|value| value.to_le_bytes()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityConfig};
    use crate::routing::Routing;

    #[test]
    fn a_replay_holds_the_start_every_tick_and_the_ending() {
        let city = City::generate(CityConfig::small(2));
        let routing = Routing::build(&city);
        let mut world = World::new(city, routing, 100, 5);

        let bytes = record(&mut world, 5, 40);

        assert_eq!(&bytes[..4], b"RPLY");
        assert_eq!(bytes[8..12], 100u32.to_le_bytes());
        assert_eq!(bytes[12..16], 40u32.to_le_bytes());

        let mut cursor = 20 + 100 * 2;
        for tick in 1..=40u32 {
            let len = u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
            let (header, _) = protocol::decode_tick(&bytes[cursor + 4..cursor + 4 + len]).unwrap();
            assert_eq!(header.tick, tick);
            cursor += 4 + len;
        }
        assert_eq!(bytes.len() - cursor, 100 * (1 + 2 + 2 + 2 + 1));
    }
}
