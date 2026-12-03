//! What a lease says, what it is worth to each side, and how each landlord bargains.

use city_sim::rng::mix;
use laravel::db;
use laravel::prelude::Enum;
use serde::{Deserialize, Serialize};

use crate::models::Landlord;

/// A lease year passes in one real week, and rent falls due once a real day.
pub const DAYS_PER_YEAR: i64 = 7;
pub const MAX_YEARS: i64 = 5;
pub const MAX_FREE_DAYS: i64 = 10;
/// The most a landlord will put towards fitting out a shop, in days of the going rent.
pub const MAX_ALLOWANCE_DAYS: i64 = 10;
/// A tenant gets this many offers before the landlord's last word is final.
pub const ROUNDS: i64 = 3;

const FIXED_RISE_PERCENT: f64 = 3.0;
/// What both sides expect the city's rent index to do in a year. The index itself is not
/// simulated yet, so an indexed lease rises by exactly this.
const EXPECTED_INDEX_PERCENT: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Escalation {
    /// Three percent a year, whatever happens.
    Fixed,
    /// Whatever the city's rents did that year.
    Indexed,
}

impl Escalation {
    fn yearly_percent(self) -> f64 {
        match self {
            Self::Fixed => FIXED_RISE_PERCENT,
            Self::Indexed => EXPECTED_INDEX_PERCENT,
        }
    }
}

/// The six things a tenant and a landlord agree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, db::Json)]
pub struct Terms {
    pub years: i64,
    /// Dough per day in the first year.
    pub rent: i64,
    pub escalation: Escalation,
    /// Days at the start with no rent to pay.
    pub free_days: i64,
    /// Dough the landlord pays the tenant on signing, towards fitting out.
    pub allowance: i64,
    /// Whether the tenant may take the same term again at the rent the lease ends on.
    pub renewal: bool,
}

impl Terms {
    pub const fn days(&self) -> i64 {
        self.years * DAYS_PER_YEAR
    }

    /// The rent due on a day of the lease, counting from zero. Free days are still priced.
    pub fn rent_on(&self, day: i64) -> i64 {
        let risen =
            self.rent as f64 * (1.0 + self.escalation.yearly_percent() / 100.0).powi((day / DAYS_PER_YEAR) as i32);
        (risen / 5.0).round() as i64 * 5
    }

    /// Everything the tenant pays over the term, less what the landlord gives away, per day:
    /// the one number that lets two offers be compared.
    pub fn effective_rent(&self) -> i64 {
        self.worth(1.0, 1.0).round() as i64
    }

    /// The lease's value per day when a day of free rent and a Dough of allowance are counted
    /// at other than their face value.
    fn worth(&self, free_weight: f64, allowance_weight: f64) -> f64 {
        let paid: i64 = (0..self.days()).map(|day| self.rent_on(day)).sum();
        let given = free_weight * (self.free_days * self.rent) as f64 + allowance_weight * self.allowance as f64;
        (paid as f64 - given) / self.days() as f64
    }
}

/// What a landlord says to an offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Accept,
    /// The terms the landlord would sign instead.
    Counter(Terms),
    /// The offer was an insult, and the landlord will not talk again today.
    Walk,
}

/// How one landlord weighs a lease. Every figure is a share of the parcel's market rent.
struct Temper {
    /// Where the landlord opens, and the least they will ever take.
    asking: f64,
    floor: f64,
    /// How much of the distance to the floor they give up each round.
    yielding: f64,
    /// What each year beyond the first adds to, or takes from, a lease's value to them.
    per_extra_year: f64,
    free_weight: f64,
    allowance_weight: f64,
    renewal_cost: f64,
    indexed_bonus: f64,
    /// Below this they stop talking.
    insult: f64,
    /// How far their mood moves the target from one round to the next.
    mood: f64,
}

impl Landlord {
    const fn temper(self) -> Temper {
        match self {
            // Wants a tenant who stays. Gives ground quickly and is free with the allowance.
            Self::NanaDolce => Temper {
                asking: 1.05,
                floor: 0.90,
                yielding: 0.5,
                per_extra_year: 0.015,
                free_weight: 0.8,
                allowance_weight: 0.7,
                renewal_cost: 0.01,
                indexed_bonus: 0.0,
                insult: 0.0,
                mood: 0.0,
            },
            // Never below market, hates giving anything away, and wants her rises in writing.
            Self::BarbGranite => Temper {
                asking: 1.15,
                floor: 1.0,
                yielding: 0.2,
                per_extra_year: 0.005,
                free_weight: 1.3,
                allowance_weight: 1.1,
                renewal_cost: 0.03,
                indexed_bonus: -0.03,
                insult: 0.75,
                mood: 0.0,
            },
            // Will take a low rent to keep his options open: short terms, no renewals. Moody.
            Self::SkipFairweather => Temper {
                asking: 1.10,
                floor: 0.84,
                yielding: 0.35,
                per_extra_year: -0.02,
                free_weight: 1.0,
                allowance_weight: 0.9,
                renewal_cost: 0.05,
                indexed_bonus: 0.02,
                insult: 0.0,
                mood: 0.04,
            },
        }
    }

    /// What the landlord asks before anyone has made an offer.
    pub fn asking(self, market_rent: i64) -> Terms {
        Terms {
            years: 2,
            rent: to_the_nearest_five(market_rent as f64 * self.temper().asking),
            escalation: Escalation::Fixed,
            free_days: 0,
            allowance: 0,
            renewal: false,
        }
    }

    /// Answer the tenant's offer in a round, counting from one. `parcel` seeds the landlord's mood.
    pub fn reply(self, offer: &Terms, market_rent: i64, round: i64, parcel: i64) -> Reply {
        let temper = self.temper();
        let market = market_rent as f64;
        let value = self.value(offer);
        if value < temper.insult * market {
            return Reply::Walk;
        }

        let swing = f64::from(mix(parcel as u32, round as u32, 0x4D4F_4F44) % 2001) / 1000.0 - 1.0;
        let held = (1.0 - temper.yielding).powi(round as i32);
        let target = market * (temper.floor + (temper.asking - temper.floor) * held) * (1.0 + temper.mood * swing);
        if value >= target {
            return Reply::Accept;
        }

        // The landlord takes the tenant's terms as offered and prices them.
        let mut counter = *offer;
        counter.rent = to_the_nearest_five(offer.rent as f64 * target / value.max(1.0)).max(offer.rent + 5);
        while self.value(&counter) < target {
            counter.rent += 5;
        }
        Reply::Counter(counter)
    }

    /// What a lease is worth to this landlord, in Dough per day.
    fn value(self, terms: &Terms) -> f64 {
        let temper = self.temper();
        let mut value = terms.worth(temper.free_weight, temper.allowance_weight);
        value *= 1.0 + temper.per_extra_year * (terms.years - 1) as f64;
        if terms.renewal {
            value *= 1.0 - temper.renewal_cost;
        }
        if terms.escalation == Escalation::Indexed {
            value *= 1.0 + temper.indexed_bonus;
        }
        value
    }
}

fn to_the_nearest_five(dough: f64) -> i64 {
    (dough / 5.0).round() as i64 * 5
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANDLORDS: [Landlord; 3] = [Landlord::NanaDolce, Landlord::BarbGranite, Landlord::SkipFairweather];

    fn plain(rent: i64) -> Terms {
        Terms {
            years: 2,
            rent,
            escalation: Escalation::Fixed,
            free_days: 0,
            allowance: 0,
            renewal: false,
        }
    }

    #[test]
    fn giveaways_lower_the_effective_rent() {
        let base = plain(1_000);
        // The browser's copy of these sums, in `resources/js/support/terms.ts`, is held to the same figures.
        assert_eq!(base.effective_rent(), 1_015);

        let sweetened = Terms {
            free_days: 4,
            allowance: 2_000,
            ..base
        };
        assert_eq!(sweetened.effective_rent(), 586);
    }

    #[test]
    fn every_landlord_signs_their_own_asking_terms_and_their_own_counters() {
        for landlord in LANDLORDS {
            for parcel in 0..40 {
                let asking = landlord.asking(900);
                assert_eq!(landlord.reply(&asking, 900, 1, parcel), Reply::Accept, "{landlord:?}");

                for round in 1..=ROUNDS {
                    let lowball = Terms {
                        years: 4,
                        free_days: 6,
                        allowance: 3_000,
                        renewal: true,
                        escalation: Escalation::Indexed,
                        ..plain(800)
                    };
                    if let Reply::Counter(counter) = landlord.reply(&lowball, 900, round, parcel) {
                        assert!(counter.rent > lowball.rent);
                        assert_eq!(
                            landlord.reply(&counter, 900, round, parcel),
                            Reply::Accept,
                            "{landlord:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn landlords_give_ground_as_the_rounds_go_on() {
        for landlord in [Landlord::NanaDolce, Landlord::BarbGranite] {
            let rents: Vec<i64> = (1..=ROUNDS)
                .map(|round| match landlord.reply(&plain(800), 1_000, round, 7) {
                    Reply::Counter(counter) => counter.rent,
                    reply => panic!("{landlord:?} answered {reply:?}"),
                })
                .collect();
            assert!(rents[0] > rents[1] && rents[1] > rents[2], "{landlord:?}: {rents:?}");
        }
    }

    #[test]
    fn each_landlord_has_a_price_for_what_they_care_about() {
        let long = Terms { years: 5, ..plain(900) };
        assert_eq!(Landlord::NanaDolce.reply(&long, 1_000, 2, 3), Reply::Accept);
        assert!(matches!(
            Landlord::SkipFairweather.reply(&long, 1_000, 2, 3),
            Reply::Counter(_)
        ));

        assert_eq!(Landlord::BarbGranite.reply(&plain(600), 1_000, 1, 3), Reply::Walk);
        assert!(matches!(
            Landlord::NanaDolce.reply(&plain(600), 1_000, 1, 3),
            Reply::Counter(_)
        ));
    }
}
