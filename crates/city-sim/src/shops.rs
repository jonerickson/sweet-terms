//! The shops citizens can walk to, and how a citizen picks one.

use crate::city::City;
use crate::rng::mix;
use crate::world::TICKS_PER_DAY;

const WALLET_SALT: u32 = 0x5741_4C4C;
const ERRAND_SALT: u32 = 0x4552_5244;
const STAY_SALT: u32 = 0x5354_4159;

/// A citizen considers the shops within this many blocks, walking along the grid.
const CATCHMENT_BLOCKS: i32 = 6;
/// And of those, only the nearest few.
const MOST_CONSIDERED: usize = 16;
/// What each block of walking takes off a shop's appeal.
const BLOCK_COST: i32 = 8;
/// How much chance there is in any one decision.
const WHIM: u32 = 64;
/// The appeal of not going shopping at all. A shop has to beat this to win the trip.
const STAYING_IN: i32 = 78;

/// What a shop sells, which decides when in the day citizens want it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Concept {
    Bakery,
    LunchCounter,
    Boutique,
    NightSpot,
    CornerGrocer,
}

impl Concept {
    pub const ALL: [Self; 5] = [
        Self::Bakery,
        Self::LunchCounter,
        Self::Boutique,
        Self::NightSpot,
        Self::CornerGrocer,
    ];

    /// How much citizens want this in the morning, at midday, in the evening and at night.
    const fn appeal(self) -> [i32; 4] {
        match self {
            Self::Bakery => [100, 50, 25, 5],
            Self::LunchCounter => [20, 100, 35, 5],
            Self::Boutique => [25, 65, 75, 5],
            Self::NightSpot => [0, 10, 70, 100],
            Self::CornerGrocer => [55, 55, 60, 30],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Price {
    Bargain,
    Everyday,
    Fancy,
}

impl Price {
    pub const ALL: [Self; 3] = [Self::Bargain, Self::Everyday, Self::Fancy];

    /// How a price suits a citizen with a thin, middling or fat wallet: a bargain pleases
    /// everyone a little, and a fancy shop is only for those who can afford it.
    const fn fit(self, wallet: u32) -> i32 {
        match (self, wallet) {
            (Self::Bargain, 0) => 20,
            (Self::Bargain, 1) => 8,
            (Self::Bargain, _) => 0,
            (Self::Everyday, 0) => -10,
            (Self::Everyday, 1) => 14,
            (Self::Everyday, _) => 8,
            (Self::Fancy, 0) => -60,
            (Self::Fancy, 1) => -18,
            (Self::Fancy, _) => 22,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shop {
    /// The parcel the shop trades from, by its number in the skyline.
    pub parcel: u16,
    /// The intersection customers arrive at.
    pub door: u16,
    pub concept: Concept,
    pub price: Price,
    /// When the shop is staffed: one bit each for morning, midday, evening and night.
    pub hours: u8,
}

/// The hours of a shop that never shuts.
pub const ALL_HOURS: u8 = 0b1111;

/// Every open shop, arranged so that a citizen anywhere can weigh the ones in reach.
#[derive(Debug, Clone, Default)]
pub struct Market {
    shops: Vec<Shop>,
    /// For each intersection, the shops in reach and how many blocks away each is.
    in_reach: Vec<Vec<(u16, u8)>>,
    visits: Vec<u32>,
}

impl Market {
    pub fn open(city: &City, mut shops: Vec<Shop>) -> Self {
        shops.sort_unstable_by_key(|shop| shop.parcel);
        shops.dedup_by_key(|shop| shop.parcel);

        let (columns, rows) = (i32::from(city.config.columns), i32::from(city.config.rows));
        let mut in_reach = vec![Vec::new(); city.nodes.len()];
        for (index, shop) in shops.iter().enumerate() {
            let (column, row) = city.grid_position(shop.door);
            for across in -CATCHMENT_BLOCKS..=CATCHMENT_BLOCKS {
                let reach = CATCHMENT_BLOCKS - across.abs();
                for down in -reach..=reach {
                    let (at_column, at_row) = (i32::from(column) + across, i32::from(row) + down);
                    if (0..columns).contains(&at_column) && (0..rows).contains(&at_row) {
                        let node = city.node_at(at_column as u16, at_row as u16);
                        in_reach[usize::from(node)].push((index as u16, (across.abs() + down.abs()) as u8));
                    }
                }
            }
        }
        for reach in &mut in_reach {
            reach.sort_unstable_by_key(|&(shop, blocks)| (blocks, shop));
            reach.truncate(MOST_CONSIDERED);
        }

        Self {
            visits: vec![0; shops.len()],
            shops,
            in_reach,
        }
    }

    pub fn shops(&self) -> &[Shop] {
        &self.shops
    }

    /// The shop a citizen standing at `here` sets off for, if any is worth the walk at this hour.
    /// Every roll depends only on the citizen and the trip, never on the order citizens are asked in.
    pub(crate) fn choose(&self, seed: u32, here: u16, agent: u32, trip: u32, time_of_day: u32) -> Option<Shop> {
        let in_reach = self.in_reach.get(usize::from(here))?;
        if in_reach.is_empty() {
            return None;
        }

        let part = daypart(time_of_day);
        let wallet = mix(seed ^ WALLET_SALT, agent, 0) % 3;
        let mut best = STAYING_IN + (mix(seed ^ STAY_SALT, agent, trip) % WHIM) as i32;
        let mut chosen = None;
        for &(index, blocks) in in_reach {
            let shop = self.shops[usize::from(index)];
            if blocks == 0 || shop.hours & (1 << part) == 0 {
                continue;
            }
            let whim = mix(seed ^ ERRAND_SALT ^ u32::from(shop.parcel), agent, trip) % WHIM;
            let appeal =
                shop.concept.appeal()[part] + shop.price.fit(wallet) - BLOCK_COST * i32::from(blocks) + whim as i32;
            if appeal > best {
                best = appeal;
                chosen = Some(shop);
            }
        }
        chosen
    }

    /// What a citizen bound for a parcel's shop is out to buy, as a departure reports it: one more
    /// than the shop's concept, or nothing if they are bound for no shop or it has shut.
    pub(crate) fn errand_for(&self, parcel_plus_one: u16) -> u8 {
        let Some(parcel) = parcel_plus_one.checked_sub(1) else {
            return 0;
        };
        let found = self.shops.binary_search_by_key(&parcel, |shop| shop.parcel);
        found.map_or(0, |index| self.shops[index].concept as u8 + 1)
    }

    /// Count a customer through the door of the shop on a parcel, if it is still trading.
    pub(crate) fn serve(&mut self, parcel: u16) {
        if let Ok(index) = self.shops.binary_search_by_key(&parcel, |shop| shop.parcel) {
            self.visits[index] += 1;
        }
    }

    /// Customers served by each parcel's shop since this was last asked, leaving out the shops nobody visited.
    pub fn take_visits(&mut self) -> Vec<(u16, u32)> {
        self.shops
            .iter()
            .zip(&mut self.visits)
            .filter(|(_, visits)| **visits > 0)
            .map(|(shop, visits)| (shop.parcel, std::mem::take(visits)))
            .collect()
    }
}

/// Morning from six, midday from eleven, evening from three, night from nine.
pub const fn daypart(time_of_day: u32) -> usize {
    match time_of_day % TICKS_PER_DAY * 24 / TICKS_PER_DAY {
        6..=10 => 0,
        11..=14 => 1,
        15..=20 => 2,
        _ => 3,
    }
}
