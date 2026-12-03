use city_sim::shops;
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// What a shop sells, which decides when in the day the city wants it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Concept {
    Bakery,
    LunchCounter,
    Boutique,
    NightSpot,
    CornerGrocer,
}

impl From<Concept> for shops::Concept {
    fn from(concept: Concept) -> Self {
        match concept {
            Concept::Bakery => Self::Bakery,
            Concept::LunchCounter => Self::LunchCounter,
            Concept::Boutique => Self::Boutique,
            Concept::NightSpot => Self::NightSpot,
            Concept::CornerGrocer => Self::CornerGrocer,
        }
    }
}

impl From<shops::Concept> for Concept {
    fn from(concept: shops::Concept) -> Self {
        match concept {
            shops::Concept::Bakery => Self::Bakery,
            shops::Concept::LunchCounter => Self::LunchCounter,
            shops::Concept::Boutique => Self::Boutique,
            shops::Concept::NightSpot => Self::NightSpot,
            shops::Concept::CornerGrocer => Self::CornerGrocer,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Price {
    Bargain,
    Everyday,
    Fancy,
}

impl Price {
    /// What one customer spends, relative to the other prices.
    pub const fn spend(self) -> i64 {
        match self {
            Self::Bargain => 4,
            Self::Everyday => 6,
            Self::Fancy => 9,
        }
    }
}

impl From<Price> for shops::Price {
    fn from(price: Price) -> Self {
        match price {
            Price::Bargain => Self::Bargain,
            Price::Everyday => Self::Everyday,
            Price::Fancy => Self::Fancy,
        }
    }
}

impl Shop {
    /// How many parts of the day the shop is staffed for.
    pub const fn dayparts_open(&self) -> i64 {
        (self.hours & 0b1111).count_ones() as i64
    }
}

/// What a tenant trades as from a parcel they lease.
#[model]
pub struct Shop {
    pub id: i64,
    pub user_id: i64,
    pub lease_id: i64,
    pub parcel_id: i64,
    #[serde(skip)]
    pub parcel_number: i64,
    pub concept: Concept,
    pub price: Price,
    /// When the shop is staffed: one bit each for morning, midday, evening and night.
    pub hours: i32,
    /// Customers through the door since takings were last banked.
    #[default]
    pub visits: i64,
    /// Every customer the shop has ever served.
    #[default]
    pub served: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
