//! The client's view of the city: citizens stepped from departures alone.
//!
//! This is the reference for the browser and GPU implementations. It knows nothing about why
//! citizens move; it only follows the shared street and routing tables.

use crate::city::City;
use crate::routing::Routing;
use crate::world::{self, Agents, Depart, IDLE, WALKING};

pub struct Mirror {
    pub agents: Agents,
    tick: u32,
}

impl Mirror {
    /// A mirror of a city in which every citizen is idle at the given node, as a keyframe
    /// describes it.
    pub fn at_rest(standing_at: Vec<u16>, tick: u32) -> Self {
        let population = standing_at.len();
        Self {
            agents: Agents {
                state: vec![IDLE; population],
                edge: vec![0; population],
                offset: vec![0; population],
                home: standing_at.clone(),
                dest: standing_at,
                speed: vec![0; population],
                trips: vec![0; population],
                errand: vec![0; population],
            },
            tick,
        }
    }

    pub(crate) const fn resume(agents: Agents, tick: u32) -> Self {
        Self { agents, tick }
    }

    /// Advance one tick, then apply that tick's departures.
    pub fn step(&mut self, city: &City, routing: &Routing, departs: &[Depart]) {
        self.tick += 1;

        for agent in 0..self.agents.state.len() {
            if self.agents.state[agent] != WALKING {
                continue;
            }
            let arrived = world::advance(
                city,
                routing,
                &mut self.agents.edge[agent],
                &mut self.agents.offset[agent],
                self.agents.dest[agent],
                self.agents.speed[agent],
            );
            if arrived {
                self.agents.state[agent] = IDLE;
            }
        }

        for depart in departs {
            let agent = depart.agent as usize;
            let here = self.agents.dest[agent];
            self.agents.state[agent] = WALKING;
            self.agents.edge[agent] = world::first_edge(city, routing, here, depart.dest);
            self.agents.offset[agent] = 0;
            self.agents.dest[agent] = depart.dest;
            self.agents.speed[agent] = depart.speed;
        }
    }

    pub fn checksum(&self) -> u64 {
        world::checksum(self.tick, &self.agents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityConfig;
    use crate::protocol;
    use crate::world::World;

    #[test]
    fn departures_alone_reproduce_the_whole_city() {
        let city = City::generate(CityConfig::small(21));
        let routing = Routing::build(&city);
        let mut world = World::new(city.clone(), routing.clone(), 3_000, 9);
        let mut mirror = Mirror::at_rest(world.agents.home.clone(), 0);
        let mut departs = Vec::new();

        for _ in 0..2_500 {
            world.step(&mut departs);

            let frame = protocol::tick_frame(0, world.tick(), &departs);
            let (_, received) = protocol::decode_tick(&frame).expect("a frame we just encoded");
            mirror.step(&city, &routing, &received);

            assert_eq!(mirror.checksum(), world.checksum(), "diverged at tick {}", world.tick());
        }
    }
}
