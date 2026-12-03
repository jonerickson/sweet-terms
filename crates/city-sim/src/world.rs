//! The living city: every citizen, where they are, and where they are going.

use crate::city::City;
use crate::rng::mix;
use crate::routing::Routing;
use crate::shops::{Market, Shop};

pub const TICKS_PER_SECOND: u32 = 10;
/// The city keeps real time: its day is a day.
pub const TICKS_PER_DAY: u32 = 24 * 60 * 60 * TICKS_PER_SECOND;

const HOME_SALT: u32 = 0x484F_4D45;
const WORK_SALT: u32 = 0x574F_524B;
const WAKE_SALT: u32 = 0x57_414B;
const DWELL_SALT: u32 = 0x4457_454C;

// A citizen who is not bound for a shop wanders within this many blocks of home, or of work during
// the working day, at a brisk miniature pace, and pauses briefly between trips.
const NEIGHBOURHOOD_BLOCKS: u32 = 6;
const MIN_SPEED: u32 = 96;
const SPEED_SPREAD: u32 = 64;
const MIN_DWELL_TICKS: u32 = 50;
const DWELL_SPREAD_TICKS: u32 = 600;
const FIRST_WAKE_SPREAD_TICKS: u32 = 600;

pub(crate) const WHEEL_SLOTS: usize = 1024;
const _: () = assert!(WHEEL_SLOTS.is_power_of_two());
const _: () = assert!((MIN_DWELL_TICKS + DWELL_SPREAD_TICKS) < WHEEL_SLOTS as u32);
const _: () = assert!(FIRST_WAKE_SPREAD_TICKS < WHEEL_SLOTS as u32);

pub const IDLE: u8 = 0;
pub const WALKING: u8 = 1;

/// A citizen setting off. Together with the shared street and routing tables, departures are
/// all a client needs to reproduce every citizen's movement.
///
/// A departure reported for tick `T` places the citizen at the start of their first street at
/// `T`; they first move on tick `T + 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Depart {
    pub agent: u32,
    pub dest: u16,
    /// Distance covered per tick, in 1/256 m.
    pub speed: u8,
    /// What the citizen is going out to buy: nothing, or one more than the shop's `Concept`.
    /// It changes nothing about how they walk; it is there for whoever is watching.
    pub errand: u8,
}

/// Citizens as parallel arrays indexed by agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agents {
    pub state: Vec<u8>,
    /// The street being walked. Meaningful only while walking.
    pub edge: Vec<u16>,
    /// Distance along `edge`. Meaningful only while walking.
    pub offset: Vec<u16>,
    /// Where a walking citizen is heading, or where an idle one is standing.
    pub dest: Vec<u16>,
    pub speed: Vec<u8>,
    pub home: Vec<u16>,
    pub(crate) trips: Vec<u32>,
    /// The parcel, plus one, of the shop a citizen is walking to; zero for anyone not shopping.
    /// Not part of a snapshot: a restart forgets the few errands under way.
    pub(crate) errand: Vec<u16>,
}

pub struct World {
    pub city: City,
    pub routing: Routing,
    pub agents: Agents,
    pub(crate) seed: u32,
    tick: u32,
    opened_at: u32,
    pub(crate) walking: Vec<u32>,
    pub(crate) wheel: Vec<Vec<u32>>,
    pub market: Market,
    /// Where each citizen spends the working day. Derived from the city and the seed, so it is
    /// in no snapshot.
    work: Vec<u16>,
    /// Citizens who have walked through each intersection since this was last taken. Nothing
    /// in the simulation reads it, and it is in no snapshot.
    passers: Vec<u32>,
}

impl World {
    pub fn new(city: City, routing: Routing, population: u32, seed: u32) -> Self {
        let nodes = city.nodes.len() as u32;
        let home: Vec<u16> = (0..population)
            .map(|agent| (mix(seed ^ HOME_SALT, agent, 0) % nodes) as u16)
            .collect();

        let mut wheel = vec![Vec::new(); WHEEL_SLOTS];
        for agent in 0..population {
            let wake = 1 + mix(seed ^ WAKE_SALT, agent, 0) % FIRST_WAKE_SPREAD_TICKS;
            wheel[wake as usize % WHEEL_SLOTS].push(agent);
        }

        let work = workplaces(&city, seed, population);
        let population = population as usize;
        Self {
            work,
            passers: vec![0; city.nodes.len()],
            city,
            routing,
            agents: Agents {
                state: vec![IDLE; population],
                edge: vec![0; population],
                offset: vec![0; population],
                dest: home.clone(),
                speed: vec![0; population],
                home,
                trips: vec![0; population],
                errand: vec![0; population],
            },
            seed,
            tick: 0,
            opened_at: 0,
            walking: Vec::new(),
            wheel,
            market: Market::default(),
        }
    }

    pub(crate) fn resume(
        city: City,
        routing: Routing,
        agents: Agents,
        seed: u32,
        tick: u32,
        walking: Vec<u32>,
        wheel: Vec<Vec<u32>>,
    ) -> Self {
        Self {
            work: workplaces(&city, seed, agents.state.len() as u32),
            passers: vec![0; city.nodes.len()],
            city,
            routing,
            agents,
            seed,
            tick,
            opened_at: 0,
            walking,
            wheel,
            market: Market::default(),
        }
    }

    /// Set the city's clock, in ticks past midnight, as of the current tick.
    #[must_use]
    pub const fn at_time_of_day(mut self, time_of_day: u32) -> Self {
        self.opened_at = (time_of_day % TICKS_PER_DAY + TICKS_PER_DAY - self.tick % TICKS_PER_DAY) % TICKS_PER_DAY;
        self
    }

    /// Ticks past midnight. Sunrise is a quarter of the way through the day and sunset three quarters.
    pub const fn time_of_day(&self) -> u32 {
        (self.opened_at + self.tick % TICKS_PER_DAY) % TICKS_PER_DAY
    }

    /// Advance one tick, replacing `departs` with the citizens who set off, ordered by agent.
    pub fn step(&mut self, departs: &mut Vec<Depart>) {
        self.tick += 1;
        departs.clear();

        self.move_walkers();
        self.wake_sleepers(departs);

        departs.sort_unstable_by_key(|depart| depart.agent);
    }

    /// Replace the shops citizens can walk to. Customers counted and not yet taken are forgotten,
    /// so call `market.take_visits` first.
    pub fn set_shops(&mut self, shops: Vec<Shop>) {
        self.market = Market::open(&self.city, shops);
    }

    /// How many citizens have walked through each intersection since this was last asked,
    /// those who stopped there included.
    pub fn take_passers(&mut self) -> Vec<u32> {
        let fresh = vec![0; self.passers.len()];
        std::mem::replace(&mut self.passers, fresh)
    }

    pub const fn tick(&self) -> u32 {
        self.tick
    }

    pub const fn population(&self) -> usize {
        self.agents.state.len()
    }

    pub const fn walking(&self) -> usize {
        self.walking.len()
    }

    /// A citizen's position in 1/256 m.
    pub fn position(&self, agent: u32) -> (u32, u32) {
        let agent = agent as usize;
        if self.agents.state[agent] == IDLE {
            let node = self.city.nodes[usize::from(self.agents.dest[agent])];
            return (node.x, node.y);
        }

        let street = self.city.edges[usize::from(self.agents.edge[agent])];
        let from = self.city.nodes[usize::from(street.from)];
        let to = self.city.nodes[usize::from(street.to)];
        let along = |from: u32, to: u32| {
            let travelled =
                (i64::from(to) - i64::from(from)) * i64::from(self.agents.offset[agent]) / i64::from(street.len);
            (i64::from(from) + travelled) as u32
        };
        (along(from.x, to.x), along(from.y, to.y))
    }

    /// A digest of everything a client must agree on. Equal digests mean equal cities.
    pub fn checksum(&self) -> u64 {
        checksum(self.tick, &self.agents)
    }

    fn move_walkers(&mut self) {
        let mut index = 0;
        while index < self.walking.len() {
            let agent = self.walking[index] as usize;
            let street = self.agents.edge[agent];
            let arrived = advance(
                &self.city,
                &self.routing,
                &mut self.agents.edge[agent],
                &mut self.agents.offset[agent],
                self.agents.dest[agent],
                self.agents.speed[agent],
            );
            if arrived || self.agents.edge[agent] != street {
                self.passers[usize::from(self.city.edges[usize::from(street)].to)] += 1;
            }
            if !arrived {
                index += 1;
                continue;
            }

            self.agents.state[agent] = IDLE;
            self.walking.swap_remove(index);
            if let Some(parcel) = std::mem::take(&mut self.agents.errand[agent]).checked_sub(1) {
                self.market.serve(parcel);
            }
            let roll = mix(self.seed ^ DWELL_SALT, agent as u32, self.agents.trips[agent]);
            let wake = self.tick + MIN_DWELL_TICKS + roll % DWELL_SPREAD_TICKS;
            self.wheel[wake as usize % WHEEL_SLOTS].push(agent as u32);
        }
    }

    fn wake_sleepers(&mut self, departs: &mut Vec<Depart>) {
        let slot = self.tick as usize % WHEEL_SLOTS;
        let mut waking = std::mem::take(&mut self.wheel[slot]);
        let time_of_day = self.time_of_day();

        for &agent in &waking {
            let index = agent as usize;
            let here = self.agents.dest[index];
            let trip = self.agents.trips[index];
            let roll = mix(self.seed, agent, trip);
            self.agents.trips[index] += 1;

            let (dest, errand) = match self.market.choose(self.seed, here, agent, trip, time_of_day) {
                Some(shop) => {
                    self.agents.errand[index] = shop.parcel + 1;
                    (shop.door, shop.concept as u8 + 1)
                }
                None => (self.choose_destination(here, self.anchor(index, time_of_day), roll), 0),
            };
            let speed = (MIN_SPEED + (roll >> 8) % SPEED_SPREAD) as u8;

            self.agents.state[index] = WALKING;
            self.agents.edge[index] = first_edge(&self.city, &self.routing, here, dest);
            self.agents.offset[index] = 0;
            self.agents.dest[index] = dest;
            self.agents.speed[index] = speed;
            self.walking.push(agent);
            departs.push(Depart {
                agent,
                dest,
                speed,
                errand,
            });
        }

        waking.clear();
        self.wheel[slot] = waking;
    }

    /// The place a citizen's day turns around: work from eight until five, and home otherwise.
    fn anchor(&self, agent: usize, time_of_day: u32) -> u16 {
        let hour = time_of_day * 24 / TICKS_PER_DAY;
        if (8..17).contains(&hour) {
            self.work[agent]
        } else {
            self.agents.home[agent]
        }
    }

    fn choose_destination(&self, here: u16, home: u16, roll: u32) -> u16 {
        if here != home && roll & 3 != 0 {
            return home;
        }

        let (column, row) = self.city.grid_position(home);
        let span = NEIGHBOURHOOD_BLOCKS * 2 + 1;
        let wander = |from: u16, roll: u32, limit: u16| {
            let moved = i64::from(from) + i64::from(roll % span) - i64::from(NEIGHBOURHOOD_BLOCKS);
            moved.clamp(0, i64::from(limit) - 1) as u16
        };
        let dest = self.city.node_at(
            wander(column, roll >> 14, self.city.config.columns),
            wander(row, roll >> 20, self.city.config.rows),
        );

        if dest == here {
            return self.city.edges[usize::from(self.city.out_edge(here, 0))].to;
        }
        dest
    }
}

/// A workplace for every citizen. Jobs gather where the city is built up: a block downtown
/// employs many times what a block of houses does.
///
/// Unlike the rest of the simulation this is not integer arithmetic. `density_at_nodes` is `f64`
/// and calls `exp`, `hypot` and `powi`, so a different maths library could round a density across
/// a whole number of jobs and send citizens to work somewhere else.
fn workplaces(city: &City, seed: u32, population: u32) -> Vec<u16> {
    let mut running = 0u32;
    let jobs: Vec<u32> = crate::skyline::density_at_nodes(city)
        .iter()
        .map(|density| {
            running += 2 + (density * density * 1_000.0) as u32;
            running
        })
        .collect();

    (0..population)
        .map(|agent| {
            let ticket = mix(seed ^ WORK_SALT, agent, 0) % running.max(1);
            jobs.partition_point(|&upto| upto <= ticket) as u16
        })
        .collect()
}

/// The street a citizen at `node` takes first when heading to `dest`.
pub(crate) fn first_edge(city: &City, routing: &Routing, node: u16, dest: u16) -> u16 {
    city.out_edge(node, routing.next_slot(node, dest))
}

/// Move one tick along the route to `dest`, turning at intersections. Returns whether the
/// citizen arrived. This is the step every client must reproduce exactly.
pub(crate) fn advance(city: &City, routing: &Routing, edge: &mut u16, offset: &mut u16, dest: u16, speed: u8) -> bool {
    let mut travelled = u32::from(*offset) + u32::from(speed);
    loop {
        let street = city.edges[usize::from(*edge)];
        if travelled < u32::from(street.len) {
            *offset = travelled as u16;
            return false;
        }
        if street.to == dest {
            *offset = 0;
            return true;
        }
        travelled -= u32::from(street.len);
        *edge = first_edge(city, routing, street.to, dest);
    }
}

pub(crate) fn checksum(tick: u32, agents: &Agents) -> u64 {
    const PRIME: u64 = 0x0000_0100_0000_01B3;
    let mut digest = 0xCBF2_9CE4_8422_2325 ^ u64::from(tick);
    let mut absorb = |value: u64| digest = (digest ^ value).wrapping_mul(PRIME);

    for agent in 0..agents.state.len() {
        let walking = agents.state[agent] == WALKING;
        absorb(u64::from(agents.state[agent]));
        absorb(u64::from(agents.dest[agent]));
        absorb(if walking { u64::from(agents.edge[agent]) } else { 0 });
        absorb(if walking { u64::from(agents.offset[agent]) } else { 0 });
        absorb(if walking { u64::from(agents.speed[agent]) } else { 0 });
    }
    digest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityConfig;

    fn world(population: u32, seed: u32) -> World {
        let city = City::generate(CityConfig::small(42));
        let routing = Routing::build(&city);
        World::new(city, routing, population, seed)
    }

    fn run(world: &mut World, ticks: u32) {
        let mut departs = Vec::new();
        for _ in 0..ticks {
            world.step(&mut departs);
        }
    }

    fn a_shop_on_every_fourth_corner(world: &World) -> Vec<Shop> {
        use crate::shops::{Concept, Price};

        (0..world.city.nodes.len() as u16)
            .step_by(4)
            .map(|door| Shop {
                parcel: door,
                door,
                concept: Concept::ALL[usize::from(door / 4) % 5],
                price: Price::ALL[usize::from(door / 4) % 3],
                hours: crate::shops::ALL_HOURS,
            })
            .collect()
    }

    #[test]
    fn citizens_walk_to_shops_and_are_counted_through_the_door() {
        let mut world = world(2_000, 5).at_time_of_day(TICKS_PER_DAY / 2);
        world.set_shops(a_shop_on_every_fourth_corner(&world));
        let mut departs = Vec::new();
        let mut trips = 0;
        for _ in 0..3_000 {
            world.step(&mut departs);
            trips += departs.len();
        }

        let served: u32 = world.market.take_visits().iter().map(|&(_, visits)| visits).sum();
        let share = f64::from(served) / trips as f64;
        assert!(
            (0.15..0.75).contains(&share),
            "{served} of {trips} trips ended in a shop"
        );
        assert!(world.market.take_visits().is_empty(), "visits are handed over once");
    }

    #[test]
    fn more_people_pass_a_door_than_come_in() {
        let mut world = world(2_000, 5).at_time_of_day(TICKS_PER_DAY / 2);
        world.set_shops(a_shop_on_every_fourth_corner(&world));
        run(&mut world, 3_000);

        let passers = world.take_passers();
        for (parcel, visits) in world.market.take_visits() {
            assert!(passers[usize::from(parcel)] >= visits, "door {parcel}");
        }
        assert!(
            world.take_passers().iter().all(|&count| count == 0),
            "passers are handed over once"
        );
    }

    #[test]
    fn a_city_without_shops_lives_exactly_as_it_did_before_there_were_any() {
        let (mut plain, mut emptied) = (world(2_000, 1), world(2_000, 1));
        emptied.set_shops(Vec::new());
        run(&mut plain, 1_500);
        run(&mut emptied, 1_500);

        assert_eq!(plain.checksum(), emptied.checksum());
    }

    #[test]
    fn shops_trade_at_their_own_hours() {
        use crate::shops::{Concept, Price};

        let served_at = |time_of_day: u32, concept: Concept| {
            let mut world = world(2_000, 5).at_time_of_day(time_of_day);
            let shops = (0..world.city.nodes.len() as u16)
                .step_by(4)
                .map(|door| Shop {
                    parcel: door,
                    door,
                    concept,
                    price: Price::Everyday,
                    hours: crate::shops::ALL_HOURS,
                })
                .collect();
            world.set_shops(shops);
            run(&mut world, 1_500);
            world
                .market
                .take_visits()
                .iter()
                .map(|&(_, visits)| visits)
                .sum::<u32>()
        };
        let (morning, night) = (TICKS_PER_DAY * 8 / 24, TICKS_PER_DAY * 23 / 24);

        assert!(served_at(morning, Concept::Bakery) > 3 * served_at(night, Concept::Bakery));
        assert!(served_at(night, Concept::NightSpot) > 3 * served_at(morning, Concept::NightSpot));
    }

    #[test]
    fn nobody_sets_off_for_a_shop_that_is_shut() {
        let midday = TICKS_PER_DAY / 2;
        let served_when = |hours: u8| {
            let mut world = world(2_000, 5).at_time_of_day(midday);
            let mut shops = a_shop_on_every_fourth_corner(&world);
            for shop in &mut shops {
                shop.hours = hours;
            }
            world.set_shops(shops);
            run(&mut world, 1_500);
            world.market.take_visits().len()
        };

        assert!(served_when(0b0010) > 0, "open at midday");
        assert_eq!(served_when(0b1101), 0, "shut at midday");
    }

    #[test]
    fn the_working_day_draws_citizens_downtown() {
        let city = City::generate(CityConfig::crumbtown(1));
        let density = crate::skyline::density_at_nodes(&city);
        let routing = Routing::build(&city);
        let downtown = |world: &World| {
            let there = (0..world.population()).filter(|&agent| density[usize::from(world.agents.dest[agent])] > 0.6);
            there.count()
        };

        let mut night = World::new(city.clone(), routing.clone(), 4_000, 1).at_time_of_day(0);
        let mut noon = World::new(city, routing, 4_000, 1).at_time_of_day(TICKS_PER_DAY / 2);
        run(&mut night, 9_000);
        run(&mut noon, 9_000);

        assert!(
            downtown(&noon) > 3 * downtown(&night),
            "{} at noon, {} at night",
            downtown(&noon),
            downtown(&night)
        );
    }

    #[test]
    fn the_same_seed_gives_the_same_city_life() {
        let (mut first, mut second, mut other) = (world(2_000, 1), world(2_000, 1), world(2_000, 2));
        run(&mut first, 1_500);
        run(&mut second, 1_500);
        run(&mut other, 1_500);

        assert_eq!(first.checksum(), second.checksum());
        assert_ne!(first.checksum(), other.checksum());
    }

    #[test]
    fn every_citizen_is_either_walking_or_waiting_to_wake() {
        let mut world = world(2_000, 3);
        run(&mut world, 2_000);

        let waiting: usize = world.wheel.iter().map(Vec::len).sum();
        let walking = world.agents.state.iter().filter(|&&state| state == WALKING).count();

        assert_eq!(walking, world.walking());
        assert_eq!(walking + waiting, world.population());
        assert!(walking > 0 && waiting > 0);
    }

    #[test]
    fn walkers_stay_on_their_street() {
        let mut world = world(2_000, 4);
        let mut departs = Vec::new();

        for _ in 0..1_000 {
            world.step(&mut departs);
            for &agent in &world.walking {
                let agent = agent as usize;
                let street = world.city.edges[usize::from(world.agents.edge[agent])];
                assert!(world.agents.offset[agent] < street.len);
            }
        }
    }

    #[test]
    fn departures_are_reported_in_agent_order() {
        let mut world = world(5_000, 5);
        let mut departs = Vec::new();
        let mut seen = 0;

        for _ in 0..700 {
            world.step(&mut departs);
            assert!(departs.is_sorted_by_key(|depart| depart.agent));
            seen += departs.len();
        }
        assert!(seen >= world.population());
    }

    #[test]
    fn positions_stay_inside_the_city() {
        let mut world = world(500, 6);
        run(&mut world, 800);
        let limit = world.city.nodes.iter().map(|node| node.x.max(node.y)).max().unwrap();

        for agent in 0..500 {
            let (x, y) = world.position(agent);
            assert!(x <= limit && y <= limit);
        }
    }
}
