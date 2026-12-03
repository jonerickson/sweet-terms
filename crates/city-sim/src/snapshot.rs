//! Everything needed to resume a city exactly where it stopped: unlike a keyframe, a snapshot also
//! holds who is asleep and when they wake.
//!
//! Layout, little-endian: `"SNAP"`, version `u16`, two bytes of padding, the city's fingerprint `u64`, the
//! world's seed `u32`, tick `u32`, population `u32` and walker count `u32`. Then the citizen columns
//! (state and speed as `u8`; edge, offset, destination and home as `u16`; trips as `u32`), the
//! walkers as `u32`, and each slot of the timing wheel as a `u32` count followed by its sleepers.

use crate::city::City;
use crate::protocol::DecodeError;
use crate::routing::Routing;
use crate::world::{Agents, WHEEL_SLOTS, World};

const MAGIC: &[u8; 4] = b"SNAP";
const VERSION: u16 = 1;

impl World {
    pub fn snapshot(&self) -> Vec<u8> {
        let agents = &self.agents;
        let population = u32::try_from(self.population()).expect("citizens are indexed by u32");

        let mut bytes = Vec::with_capacity(32 + self.population() * 18);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&[0; 2]);
        bytes.extend_from_slice(&self.city.fingerprint().to_le_bytes());
        bytes.extend_from_slice(&self.seed.to_le_bytes());
        bytes.extend_from_slice(&self.tick().to_le_bytes());
        bytes.extend_from_slice(&population.to_le_bytes());
        bytes.extend_from_slice(&(self.walking.len() as u32).to_le_bytes());

        bytes.extend_from_slice(&agents.state);
        bytes.extend_from_slice(&agents.speed);
        for column in [&agents.edge, &agents.offset, &agents.dest, &agents.home] {
            bytes.extend(column.iter().flat_map(|value| value.to_le_bytes()));
        }
        bytes.extend(agents.trips.iter().flat_map(|value| value.to_le_bytes()));
        bytes.extend(self.walking.iter().flat_map(|agent| agent.to_le_bytes()));
        for slot in &self.wheel {
            bytes.extend_from_slice(&(slot.len() as u32).to_le_bytes());
            bytes.extend(slot.iter().flat_map(|agent| agent.to_le_bytes()));
        }
        bytes
    }

    /// Resume the world a snapshot was taken from. The snapshot must belong to this city: one from
    /// another seed, or one that names a street or citizen that does not exist, is `Malformed`.
    pub fn restore(city: City, routing: Routing, bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut reader = Reader(bytes);
        if reader.take(4)? != MAGIC || reader.u16()? != VERSION {
            return Err(DecodeError::Malformed);
        }
        reader.take(2)?;
        if reader.u64()? != city.fingerprint() {
            return Err(DecodeError::Malformed);
        }
        let seed = reader.u32()?;
        let tick = reader.u32()?;
        let population = reader.u32()? as usize;
        let walkers = reader.u32()? as usize;

        let agents = Agents {
            state: reader.take(population)?.to_vec(),
            speed: reader.take(population)?.to_vec(),
            edge: reader.u16s(population)?,
            offset: reader.u16s(population)?,
            dest: reader.u16s(population)?,
            home: reader.u16s(population)?,
            trips: reader.u32s(population)?,
            errand: vec![0; population],
        };
        let walking = reader.u32s(walkers)?;
        let mut wheel = Vec::with_capacity(WHEEL_SLOTS);
        for _ in 0..WHEEL_SLOTS {
            let sleepers = reader.u32()? as usize;
            wheel.push(reader.u32s(sleepers)?);
        }

        let streets = city.edges.len();
        let nodes = city.nodes.len();
        let known = |agent: &u32| (*agent as usize) < population;
        let fits = agents.edge.iter().all(|edge| usize::from(*edge) < streets)
            && agents
                .dest
                .iter()
                .chain(&agents.home)
                .all(|node| usize::from(*node) < nodes)
            && walking.iter().all(known)
            && wheel.iter().flatten().all(known);
        if !fits || !reader.0.is_empty() {
            return Err(DecodeError::Malformed);
        }

        Ok(Self::resume(city, routing, agents, seed, tick, walking, wheel))
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], DecodeError> {
        let (taken, rest) = self.0.split_at_checked(len).ok_or(DecodeError::Truncated)?;
        self.0 = rest;
        Ok(taken)
    }

    fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().expect("two bytes were taken"),
        ))
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes were taken"),
        ))
    }

    fn u64(&mut self) -> Result<u64, DecodeError> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes were taken"),
        ))
    }

    fn u16s(&mut self, count: usize) -> Result<Vec<u16>, DecodeError> {
        let bytes = self.take(count.checked_mul(2).ok_or(DecodeError::Truncated)?)?;
        Ok(bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect())
    }

    fn u32s(&mut self, count: usize) -> Result<Vec<u32>, DecodeError> {
        let bytes = self.take(count.checked_mul(4).ok_or(DecodeError::Truncated)?)?;
        Ok(bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|quad| u32::from_le_bytes(*quad))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityConfig;

    fn small_world() -> World {
        let city = City::generate(CityConfig::small(31));
        let routing = Routing::build(&city);
        World::new(city, routing, 2_000, 4)
    }

    #[test]
    fn a_restored_city_carries_on_exactly_as_the_original_would() {
        let mut world = small_world();
        let mut departs = Vec::new();
        for _ in 0..700 {
            world.step(&mut departs);
        }

        let mut restored = World::restore(world.city.clone(), world.routing.clone(), &world.snapshot()).unwrap();
        assert_eq!(restored.checksum(), world.checksum());

        let mut restored_departs = Vec::new();
        for _ in 0..1_500 {
            world.step(&mut departs);
            restored.step(&mut restored_departs);
            assert_eq!(restored_departs, departs);
        }
        assert_eq!(restored.checksum(), world.checksum());
    }

    #[test]
    fn a_snapshot_of_another_city_is_rejected() {
        let world = small_world();
        let elsewhere = City::generate(CityConfig::small(32));
        let routing = Routing::build(&elsewhere);

        assert!(matches!(
            World::restore(elsewhere, routing, &world.snapshot()),
            Err(DecodeError::Malformed)
        ));
    }

    #[test]
    fn a_damaged_snapshot_is_rejected() {
        let world = small_world();
        let snapshot = world.snapshot();

        let cut = World::restore(
            world.city.clone(),
            world.routing.clone(),
            &snapshot[..snapshot.len() - 3],
        );
        assert!(matches!(cut, Err(DecodeError::Truncated)));

        let mut padded = snapshot;
        padded.push(0);
        let long = World::restore(world.city.clone(), world.routing.clone(), &padded);
        assert!(matches!(long, Err(DecodeError::Malformed)));
    }
}
