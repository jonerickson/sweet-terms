use city_sim::rng::mix;
use city_sim::skyline::{self, Skyline};
use laravel::model::{Faker, IntoCreate, create, factory, model, row};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

const RENT_SALT: u32 = 0x5245_4E54;
const LANDLORD_SALT: u32 = 0x4C4F_5244;

/// How desirable, and how dear, a parcel's location is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    SideStreet,
    MainStreet,
    MarketSquare,
}

impl Tier {
    /// What it costs to fit out a shop here.
    pub const fn fit_out(self) -> i64 {
        match self {
            Self::SideStreet => 1_500,
            Self::MainStreet => 5_000,
            Self::MarketSquare => 12_000,
        }
    }

    /// What it costs to staff a shop here for one part of one day.
    pub const fn wage(self) -> i64 {
        match self {
            Self::SideStreet => 45,
            Self::MainStreet => 80,
            Self::MarketSquare => 240,
        }
    }

    /// What a shopfront here rents for per day before any negotiation, in Dough.
    pub const fn typical_rent(self) -> i64 {
        match self {
            Self::SideStreet => 300,
            Self::MainStreet => 900,
            Self::MarketSquare => 2_200,
        }
    }
}

/// What a parcel is, which decides what a tenant can do with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Shopfront,
    CornerStore,
    Pavilion,
    Concession,
    Office,
    Warehouse,
    Yard,
    Anchor,
    MallUnit,
}

impl Kind {
    /// Whether a shop can trade from this kind of parcel. The rest are let from a later season.
    pub const fn has_a_counter(self) -> bool {
        !matches!(self, Self::Office | Self::Warehouse | Self::Yard)
    }

    /// What this kind of parcel rents for, as a percentage of a shopfront in the same place.
    pub const fn rent_percent(self) -> i64 {
        match self {
            Self::Shopfront => 100,
            Self::CornerStore => 70,
            Self::Pavilion => 130,
            Self::Concession => 80,
            Self::Office => 160,
            Self::Warehouse => 60,
            Self::Yard => 30,
            Self::Anchor => 220,
            Self::MallUnit => 110,
        }
    }
}

impl From<skyline::Kind> for Kind {
    fn from(kind: skyline::Kind) -> Self {
        match kind {
            skyline::Kind::Shopfront => Self::Shopfront,
            skyline::Kind::CornerStore => Self::CornerStore,
            skyline::Kind::Pavilion => Self::Pavilion,
            skyline::Kind::Concession => Self::Concession,
            skyline::Kind::Office => Self::Office,
            skyline::Kind::Warehouse => Self::Warehouse,
            skyline::Kind::Yard => Self::Yard,
            skyline::Kind::Anchor => Self::Anchor,
            skyline::Kind::MallUnit => Self::MallUnit,
        }
    }
}

impl From<skyline::Tier> for Tier {
    fn from(tier: skyline::Tier) -> Self {
        match tier {
            skyline::Tier::SideStreet => Self::SideStreet,
            skyline::Tier::MainStreet => Self::MainStreet,
            skyline::Tier::MarketSquare => Self::MarketSquare,
        }
    }
}

/// Who a tenant negotiates with. Each has a style of their own at the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Landlord {
    NanaDolce,
    BarbGranite,
    SkipFairweather,
}

/// Something in the city that can be leased.
#[model]
pub struct Parcel {
    pub id: i64,
    /// The parcel's place in the city's skyline, which is how the simulation and the browser know it.
    pub number: i64,
    pub building: i64,
    /// The intersection customers arrive at.
    pub door: i64,
    pub tier: Tier,
    pub kind: Kind,
    pub landlord: Landlord,
    /// Dough per day.
    pub market_rent: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Parcel)]
pub struct ParcelFactory;

impl ParcelFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Parcel> {
        create!(Parcel {
            number: fake.unique().number(0..60_000),
            building: 0,
            door: 0,
            tier: Tier::MainStreet,
            kind: Kind::Shopfront,
            landlord: Landlord::NanaDolce,
            market_rent: 900,
        })
    }

    pub fn let_by(self, landlord: Landlord) -> Self {
        self.state(move |parcel, _| parcel.landlord(landlord))
    }
}

impl Parcel {
    /// Record everything in a city that can be leased, and forget parcels it no longer has.
    /// Surveying the same city again changes nothing, so it is safe to run on every deploy.
    pub async fn survey(seed: u64, skyline: &Skyline) -> laravel::Result<usize> {
        let seed = seed as u32;
        let parcels: Vec<_> = skyline
            .parcels
            .iter()
            .zip(0_u32..)
            .map(|(parcel, number)| {
                let tier = Tier::from(parcel.tier);
                let kind = Kind::from(parcel.kind);
                // Within fifteen percent of the going rate, to the nearest five.
                let swing = i64::from(mix(seed ^ RENT_SALT, number, 0) % 31) - 15;
                let landlord = match mix(seed ^ LANDLORD_SALT, number, 0) % 3 {
                    0 => Landlord::NanaDolce,
                    1 => Landlord::BarbGranite,
                    _ => Landlord::SkipFairweather,
                };

                row!(Parcel {
                    number: i64::from(number),
                    building: i64::from(parcel.building),
                    door: i64::from(parcel.door),
                    tier,
                    kind,
                    landlord,
                    market_rent: tier.typical_rent() * kind.rent_percent() * (100 + swing) / 50_000 * 5,
                })
            })
            .collect();

        Self::upsert(
            parcels,
            [Self::number],
            (
                Self::building,
                Self::door,
                Self::tier,
                Self::kind,
                Self::landlord,
                Self::market_rent,
            ),
        )
        .await?;
        Self::query()
            .filter(Self::number.ge(skyline.parcels.len() as i64))
            .delete()
            .await?;
        Ok(skyline.parcels.len())
    }
}
