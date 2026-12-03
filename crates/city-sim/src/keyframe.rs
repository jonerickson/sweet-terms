//! A complete picture of every citizen at one tick, for clients joining a city already in motion.
//!
//! Layout, little-endian: `"KEYF"`, version `u16`, epoch `u16`, tick `u32`, population `u32`, time
//! of day in ticks past midnight `u32`, then the state and speed columns as `u8`, the edge, offset,
//! and destination columns as `u16`, and last what each citizen is out to buy as `u8`: `Depart::errand`.

use crate::mirror::Mirror;
use crate::protocol::DecodeError;
use crate::world::{Agents, World};

const MAGIC: &[u8; 4] = b"KEYF";
const VERSION: u16 = 3;
const HEADER_LEN: usize = 20;
const BYTES_PER_AGENT: usize = 9;

impl World {
    pub fn keyframe(&self, epoch: u16) -> Vec<u8> {
        let agents = &self.agents;
        let population = u32::try_from(self.population()).expect("citizens are indexed by u32");

        let mut bytes = Vec::with_capacity(HEADER_LEN + self.population() * BYTES_PER_AGENT);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&epoch.to_le_bytes());
        bytes.extend_from_slice(&self.tick().to_le_bytes());
        bytes.extend_from_slice(&population.to_le_bytes());
        bytes.extend_from_slice(&self.time_of_day().to_le_bytes());

        bytes.extend_from_slice(&agents.state);
        bytes.extend_from_slice(&agents.speed);
        for column in [&agents.edge, &agents.offset, &agents.dest] {
            bytes.extend(column.iter().flat_map(|value| value.to_le_bytes()));
        }
        bytes.extend(agents.errand.iter().map(|&errand| self.market.errand_for(errand)));
        bytes
    }
}

impl Mirror {
    pub fn from_keyframe(bytes: &[u8]) -> Result<Self, DecodeError> {
        let header = bytes.get(..HEADER_LEN).ok_or(DecodeError::Truncated)?;
        if &header[..4] != MAGIC || header[4..6] != VERSION.to_le_bytes() {
            return Err(DecodeError::Malformed);
        }
        let tick = u32::from_le_bytes([header[8], header[9], header[10], header[11]]);
        let population = u32::from_le_bytes([header[12], header[13], header[14], header[15]]) as usize;

        let body = bytes
            .get(HEADER_LEN..HEADER_LEN + population * BYTES_PER_AGENT)
            .ok_or(DecodeError::Truncated)?;
        let (state, body) = body.split_at(population);
        let (speed, body) = body.split_at(population);
        let wide = |column: usize| -> Vec<u16> {
            body[column * population * 2..(column + 1) * population * 2]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect()
        };

        let dest = wide(2);
        Ok(Self::resume(
            Agents {
                state: state.to_vec(),
                speed: speed.to_vec(),
                edge: wide(0),
                offset: wide(1),
                home: dest.clone(),
                dest,
                trips: vec![0; population],
                errand: vec![0; population],
            },
            tick,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityConfig};
    use crate::protocol;
    use crate::routing::Routing;
    use crate::world::TICKS_PER_DAY;

    #[test]
    fn a_late_joiner_catches_up_from_a_keyframe() {
        let city = City::generate(CityConfig::small(31));
        let routing = Routing::build(&city);
        let mut world = World::new(city.clone(), routing.clone(), 2_000, 4);
        let mut departs = Vec::new();

        for _ in 0..900 {
            world.step(&mut departs);
        }
        let mut mirror = Mirror::from_keyframe(&world.keyframe(1)).unwrap();
        assert_eq!(mirror.checksum(), world.checksum());

        for _ in 0..900 {
            world.step(&mut departs);
            let frame = protocol::tick_frame(1, world.tick(), &departs);
            mirror.step(&city, &routing, &protocol::decode_tick(&frame).unwrap().1);
        }
        assert_eq!(mirror.checksum(), world.checksum());
    }

    #[test]
    fn a_keyframe_carries_the_time_of_day() {
        let city = City::generate(CityConfig::small(31));
        let routing = Routing::build(&city);
        let mut world = World::new(city, routing, 10, 4).at_time_of_day(TICKS_PER_DAY - 2);
        let mut departs = Vec::new();
        for _ in 0..5 {
            world.step(&mut departs);
        }

        let keyframe = world.keyframe(1);
        assert_eq!(keyframe[16..20], 3_u32.to_le_bytes());
    }

    #[test]
    fn a_keyframe_says_what_each_citizen_is_out_to_buy() {
        use crate::shops::{ALL_HOURS, Concept, Price, Shop};

        let city = City::generate(CityConfig::small(31));
        let routing = Routing::build(&city);
        let mut world = World::new(city.clone(), routing, 2_000, 4).at_time_of_day(TICKS_PER_DAY / 2);
        let shops = (0..city.nodes.len() as u16).step_by(4).map(|door| Shop {
            parcel: door,
            door,
            concept: Concept::LunchCounter,
            price: Price::Everyday,
            hours: ALL_HOURS,
        });
        world.set_shops(shops.collect());
        let mut departs = Vec::new();
        let mut out_for_lunch = std::collections::HashSet::new();
        for _ in 0..600 {
            world.step(&mut departs);
            out_for_lunch.extend(
                departs
                    .iter()
                    .filter(|depart| depart.errand == 2)
                    .map(|depart| depart.agent),
            );
        }

        let keyframe = world.keyframe(1);
        let errands = &keyframe[keyframe.len() - 2_000..];
        assert!(errands.iter().all(|&errand| errand == 0 || errand == 2));
        let under_way = (0..2_000u32).filter(|&agent| errands[agent as usize] == 2);
        assert!(under_way.clone().count() > 0);
        assert!(under_way.clone().all(|agent| out_for_lunch.contains(&agent)));
    }

    #[test]
    fn a_damaged_keyframe_is_rejected() {
        let city = City::generate(CityConfig::small(31));
        let routing = Routing::build(&city);
        let keyframe = World::new(city, routing, 50, 4).keyframe(0);

        assert!(matches!(
            Mirror::from_keyframe(&keyframe[..keyframe.len() - 1]),
            Err(DecodeError::Truncated)
        ));
        assert!(matches!(Mirror::from_keyframe(&[0; 64]), Err(DecodeError::Malformed)));
    }
}
