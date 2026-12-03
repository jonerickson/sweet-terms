//! What the city has counted, hour by hour: written down by the simulation, and read back as a
//! tenant's books or as what anyone may learn about a parcel before signing for it.
//!
//! A tenant sees everything about their own trade. A prospect sees only what could be learned by
//! standing in the street: never what a shop there would take, nor what would sell.

use std::collections::BTreeSet;

use city_sim::city::CityConfig;
use city_sim::shops::daypart;
use city_sim::world::TICKS_PER_DAY;
use laravel::cache;
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::actions::{Refusal, shops};
use crate::config::sim::Sim;
use crate::models::{Concept, Lease, LeaseStatus, LedgerEntry, Parcel, Reason, Shop, Survey, User};

/// A tenant's books go back this many days.
const DAYS_OF_BOOKS: i64 = 14;
/// Averages are taken over this many days, so that one odd day does not set the picture.
const DAYS_AVERAGED: i64 = 7;
/// Counts older than this are thrown away.
const DAYS_KEPT: i64 = 30;
/// A rival is a shop within this many blocks: as far as a citizen will walk to one.
const RIVAL_BLOCKS: i64 = 6;
/// Of every door and part of the day in the city, the share that are quieter than a steady one,
/// a busy one and a heaving one.
const BAND_SHARES: [usize; 3] = [35, 70, 92];
/// Rent above this share of takings is worth telling a tenant about.
const HEAVY_RENT_PERCENT: i64 = 50;
/// A tenant is told about a run of losing days once it is this long.
const LOSING_RUN: usize = 3;
const PARTS: [&str; 4] = ["The morning", "Midday", "The evening", "The night"];

pub fn hour_now() -> laravel::Result<i64> {
    laravel::config().section::<Sim>().hour_at(laravel::now().timestamp())
}

const fn part_of(hour_of_day: i64) -> usize {
    daypart(hour_of_day as u32 * (TICKS_PER_DAY / 24))
}

/// Add to the customers each lease's shop served in an hour. `counted` pairs a lease with its count.
pub async fn count_customers(hour: i64, counted: &[(i64, i64)]) -> laravel::Result<()> {
    if counted.is_empty() {
        return Ok(());
    }
    let rows: Vec<_> = counted
        .iter()
        .map(|&(lease_id, customers)| values! { lease_id: lease_id, hour: hour, customers: customers })
        .collect();
    db::table("trade_hours")
        .upsert(
            rows,
            ["lease_id", "hour"],
            values! { customers: col("trade_hours.customers") + db::excluded("customers") },
        )
        .await?;

    Ok(())
}

/// Add to the people who walked through each intersection that some parcel's door opens on.
/// `passers` is indexed by intersection.
pub async fn count_passers(passers: &[u32]) -> laravel::Result<()> {
    let hour = hour_now()?;
    let doors: BTreeSet<i64> = Parcel::query()
        .get()
        .await?
        .into_iter()
        .filter(|parcel| parcel.kind.has_a_counter())
        .map(|parcel| parcel.door)
        .collect();
    let rows: Vec<_> = doors
        .into_iter()
        .filter_map(|door| {
            let counted = i64::from(*passers.get(door as usize)?);
            (counted > 0).then(|| values! { door: door, hour: hour, passers: counted })
        })
        .collect();
    if rows.is_empty() {
        return Ok(());
    }

    db::table("footfall_hours")
        .upsert(
            rows,
            ["door", "hour"],
            values! { passers: col("footfall_hours.passers") + db::excluded("passers") },
        )
        .await?;

    Ok(())
}

/// Throw away counts too old for anyone to be shown.
pub async fn forget_old_counts() -> laravel::Result<()> {
    let before = hour_now()? - DAYS_KEPT * 24;
    db::table("trade_hours").filter(col("hour").lt(before)).delete().await?;
    db::table("footfall_hours")
        .filter(col("hour").lt(before))
        .delete()
        .await?;

    Ok(())
}

#[derive(db::FromRow)]
struct Counted {
    hour: i64,
    count: i64,
}

async fn passers_since(door: i64, since: i64, until: i64) -> laravel::Result<Vec<Counted>> {
    db::table("footfall_hours")
        .select(("hour", col("passers").alias("count")))
        .filter(col("door").eq(door) & col("hour").ge(since) & col("hour").lt(until))
        .get()
        .await
}

async fn customers_since(lease_id: i64, since: i64, until: i64) -> laravel::Result<Vec<Counted>> {
    db::table("trade_hours")
        .select(("hour", col("customers").alias("count")))
        .filter(col("lease_id").eq(lease_id) & col("hour").ge(since) & col("hour").lt(until))
        .get()
        .await
}

/// One day of a lease's trade. Money out is negative.
#[derive(Debug, Default, Serialize)]
pub struct Day {
    pub date: String,
    pub takings: i64,
    pub costs: i64,
    pub wages: i64,
    pub rent: i64,
    pub net: i64,
}

/// An ordinary hour of the day at a shop's door.
#[derive(Debug, Default, Clone, Copy, Serialize)]
pub struct Hour {
    pub customers: i64,
    pub passers: i64,
}

/// An ordinary day's trade in one part of the day.
#[derive(Debug, Default, Clone, Copy, Serialize)]
pub struct Part {
    pub open: bool,
    pub customers: i64,
    pub passers: i64,
    /// What those customers are worth once their stock is paid for.
    pub earns: i64,
    /// What it costs to staff, open or not.
    pub wage: i64,
}

/// Everything a tenant may know about a lease of their own.
#[derive(Debug, Serialize)]
pub struct Books {
    pub days: Vec<Day>,
    pub hours: Vec<Hour>,
    pub parts: [Part; 4],
    /// How many days of counting are behind the averages; none until the city has run an hour.
    pub days_counted: i64,
    pub customers_a_day: i64,
    /// The customers a day it takes to cover rent and wages at today's price and hours.
    pub break_even: Option<i64>,
    /// Rent as a share of takings over the last week.
    pub rent_percent: Option<i64>,
    /// What stands out, as plain fact. What to do about it is the tenant's business.
    pub findings: Vec<String>,
}

pub async fn trade_books(lease: &Lease, parcel: &Parcel, shop: Option<&Shop>) -> laravel::Result<Books> {
    let now = hour_now()?;
    let days = fortnight(lease.id, now, &ledger_of(&[lease.id]).await?)?;

    let since = now - DAYS_AVERAGED * 24;
    let passers = passers_since(parcel.door, since, now).await?;
    let customers = customers_since(lease.id, since, now).await?;
    let hours = ordinary_day(&passers, &customers);
    let days_counted = passers
        .iter()
        .map(|counted| counted.hour.div_euclid(24))
        .collect::<BTreeSet<_>>()
        .len()
        .min(DAYS_AVERAGED as usize) as i64;

    let wage = parcel.tier.wage();
    let mut parts = [Part {
        wage,
        ..Part::default()
    }; 4];
    for (hour, counted) in hours.iter().enumerate() {
        let part = &mut parts[part_of(hour as i64)];
        part.customers += counted.customers;
        part.passers += counted.passers;
    }
    if let Some(shop) = shop {
        for (index, part) in parts.iter_mut().enumerate() {
            part.open = shop.hours & (1 << index) != 0;
            part.earns = shops::takings(part.customers, shop.price) * (100 - shops::STOCK_PERCENT) / 100;
        }
    }

    let week = &days[days.len() - DAYS_AVERAGED as usize..];
    let (takings, rent): (i64, i64) = week
        .iter()
        .fold((0, 0), |(takings, rent), day| (takings + day.takings, rent - day.rent));
    let rent_percent = (takings > 0).then(|| rent * 100 / takings);
    let break_even = shop.map(|shop| {
        let overheads = lease.terms.rent_on(lease.days_charged()) + wage * shop.dayparts_open();
        shops::customers_to_clear(overheads, shop.price)
    });

    let mut books = Books {
        days,
        hours,
        parts,
        days_counted,
        customers_a_day: parts.iter().map(|part| part.customers).sum(),
        break_even,
        rent_percent,
        findings: Vec::new(),
    };
    books.findings = findings(&books, lease, shop.is_some());

    Ok(books)
}

/// What each of a player's running leases was left with on each of the last fourteen days,
/// oldest first, for a portfolio at a glance.
pub async fn nets(leases: &[Lease]) -> laravel::Result<Vec<(i64, Vec<i64>)>> {
    let now = hour_now()?;
    let running: Vec<i64> = leases
        .iter()
        .filter(|lease| lease.status == LeaseStatus::Active)
        .map(|lease| lease.id)
        .collect();
    let entries = ledger_of(&running).await?;

    running
        .into_iter()
        .map(|lease| {
            Ok((
                lease,
                fortnight(lease, now, &entries)?
                    .into_iter()
                    .map(|day| day.net)
                    .collect(),
            ))
        })
        .collect()
}

/// The last fortnight of some leases' ledgers.
async fn ledger_of(leases: &[i64]) -> laravel::Result<Vec<LedgerEntry>> {
    let since = laravel::now().timestamp().minus(DAYS_OF_BOOKS.days());
    LedgerEntry::query()
        .filter(LedgerEntry::lease_id.is_in(leases) & LedgerEntry::created_at.gt(since))
        .get()
        .await
}

/// The last fortnight of a lease's ledger, a day at a time on the city's calendar, oldest first.
fn fortnight(lease: i64, now: i64, entries: &[LedgerEntry]) -> laravel::Result<Vec<Day>> {
    let today = now.div_euclid(24);
    let first = today - (DAYS_OF_BOOKS - 1);
    let mut days: Vec<Day> = (first..=today)
        .map(|day| Day {
            date: Timestamp::from_second(day * 86_400)
                .map(|midnight| midnight.strftime("%b %-d").to_string())
                .unwrap_or_default(),
            ..Day::default()
        })
        .collect();

    for entry in entries.iter().filter(|entry| entry.lease_id == Some(lease)) {
        let day = laravel::config()
            .section::<Sim>()
            .hour_at(entry.created_at)?
            .div_euclid(24);
        let Some(day) = usize::try_from(day - first).ok().and_then(|index| days.get_mut(index)) else {
            continue;
        };
        match entry.reason {
            Reason::Takings => day.takings += entry.amount,
            Reason::Costs => day.costs += entry.amount,
            Reason::Wages => day.wages += entry.amount,
            Reason::Rent => day.rent += entry.amount,
            _ => continue,
        }
        day.net += entry.amount;
    }

    Ok(days)
}

/// Each hour of the day, averaged over the days it was counted on.
fn ordinary_day(passers: &[Counted], customers: &[Counted]) -> Vec<Hour> {
    let mut hours = vec![Hour::default(); 24];
    let mut days = [0_i64; 24];
    for counted in passers {
        let hour = counted.hour.rem_euclid(24) as usize;
        hours[hour].passers += counted.count;
        days[hour] += 1;
    }
    for counted in customers {
        hours[counted.hour.rem_euclid(24) as usize].customers += counted.count;
    }
    for (hour, days) in hours.iter_mut().zip(days) {
        let days = days.max(1);
        hour.passers /= days;
        hour.customers /= days;
    }
    hours
}

fn findings(books: &Books, lease: &Lease, trading: bool) -> Vec<String> {
    let mut findings = Vec::new();

    let settled: Vec<&Day> = books.days.iter().filter(|day| day.net != 0).collect();
    let losing = settled.iter().rev().take_while(|day| day.net < 0).count();
    if losing >= LOSING_RUN {
        findings.push(format!("This lease has lost money {losing} days running."));
    }

    if !trading {
        let rent = lease.terms.rent_on(lease.days_charged());
        findings.push(format!(
            "The parcel costs Ð{rent} a day and has no shop to take anything."
        ));
        return findings;
    }
    if books.days_counted == 0 {
        return findings;
    }

    let dearest = (0..4)
        .filter(|&part| books.parts[part].open && books.parts[part].earns < books.parts[part].wage)
        .max_by_key(|&part| books.parts[part].wage - books.parts[part].earns);
    if let Some(part) = dearest {
        let Part { wage, earns, .. } = books.parts[part];
        findings.push(format!(
            "{} costs Ð{wage} a day to staff and brings in Ð{earns} after stock.",
            PARTS[part]
        ));
    }

    let busiest = (0..4).max_by_key(|&part| books.parts[part].passers);
    if let Some(part) = busiest.filter(|&part| !books.parts[part].open && books.parts[part].passers > 0) {
        findings.push(format!(
            "{} is when most people pass the door, {} a day, and the shop is shut.",
            PARTS[part], books.parts[part].passers
        ));
    }

    if let Some(percent) = books.rent_percent.filter(|&percent| percent > HEAVY_RENT_PERCENT) {
        findings.push(format!("Rent has been {percent}% of takings over the last week."));
    }

    findings.truncate(2);
    findings
}

/// How busy a door is in one part of the day, against every other door in the city.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Band {
    Quiet,
    Steady,
    Busy,
    Heaving,
}

/// How long the tenant before held a parcel, against the term they signed for.
#[derive(Debug, Serialize)]
pub struct Predecessor {
    pub days: i64,
    pub term: i64,
}

/// A bought count: the people who passed a door in each hour of one day.
#[derive(Debug, Serialize)]
pub struct Count {
    pub taken: String,
    pub hours: Vec<i64>,
}

/// What anyone may learn about a parcel before signing for it.
#[derive(Debug, Serialize)]
pub struct Prospect {
    /// By part of the day; nothing where nobody has been counted yet.
    pub footfall: [Option<Band>; 4],
    /// The shops within a citizen's walk, by what they sell.
    pub rivals: Vec<(Concept, usize)>,
    /// How far the asking rent is above or below the going rate for a parcel like this.
    pub rent_against_typical: i64,
    pub predecessor: Option<Predecessor>,
    pub count: Option<Count>,
    pub fee: i64,
}

pub async fn prospect(user: &User, parcel: &Parcel) -> laravel::Result<Prospect> {
    let now = hour_now()?;
    let passers = passers_since(parcel.door, now - DAYS_AVERAGED * 24, now).await?;
    let mut sums = [(0_i64, 0_i64); 4];
    for counted in &passers {
        let part = &mut sums[part_of(counted.hour.rem_euclid(24))];
        *part = (part.0 + counted.count, part.1 + 1);
    }
    let edges = band_edges(now).await?;
    let footfall = sums.map(|(passers, hours)| {
        let rate = passers.checked_div(hours)?;
        let band = edges.as_ref()?.iter().filter(|&&edge| rate >= edge).count();
        Some([Band::Quiet, Band::Steady, Band::Busy, Band::Heaving][band])
    });

    let typical = parcel.tier.typical_rent() * parcel.kind.rent_percent() / 100;
    let last = Lease::query()
        .filter(Lease::parcel_id.eq(parcel.id) & Lease::status.eq(LeaseStatus::Ended))
        .order_by(Lease::id.desc())
        .first()
        .await?;
    let count = match Survey::first_where(Survey::user_id.eq(user.id) & Survey::parcel_id.eq(parcel.id)).await? {
        Some(survey) => Some(count_for(parcel, &survey).await?),
        None => None,
    };

    Ok(Prospect {
        footfall,
        rivals: rivals(parcel).await?,
        rent_against_typical: (parcel.market_rent - typical) * 100 / typical.max(1),
        predecessor: last.map(|lease| Predecessor {
            days: lease.created_at.diff_in_days(&lease.charged_through),
            term: lease.terms.days(),
        }),
        count,
        fee: fee(parcel),
    })
}

/// Where the bands fall: the hourly passers of a steady, a busy and a heaving door. Worked out
/// from every door in the city, so it is kept for a while.
async fn band_edges(now: i64) -> laravel::Result<Option<[i64; 3]>> {
    #[derive(db::FromRow)]
    struct Cell {
        hour_of_day: i64,
        passers: i64,
        hours: i64,
    }

    cache::remember("figures:band-edges", 10.minutes(), async || {
        let cells: Vec<Cell> = db::table("footfall_hours")
            .select((
                db::raw!("hour % 24").alias("hour_of_day"),
                db::raw!("sum(passers)::bigint").alias("passers"),
                db::raw!("count(*)").alias("hours"),
            ))
            .filter(col("hour").ge(now - DAYS_AVERAGED * 24) & col("hour").lt(now))
            .group_by([db::raw!("door"), db::raw!("hour % 24")])
            .order_by("door")
            .get()
            .await?;

        // Cells arrive a door at a time, so a door's four parts of the day are gathered in turn.
        let mut rates = Vec::new();
        let mut door = [(0_i64, 0_i64); 4];
        let mut last_hour = -1;
        for cell in &cells {
            if cell.hour_of_day <= last_hour {
                rates.extend(door.iter().filter_map(|&(passers, hours)| passers.checked_div(hours)));
                door = [(0, 0); 4];
            }
            last_hour = cell.hour_of_day;
            let part = &mut door[part_of(cell.hour_of_day)];
            *part = (part.0 + cell.passers, part.1 + cell.hours);
        }
        rates.extend(door.iter().filter_map(|&(passers, hours)| passers.checked_div(hours)));
        if rates.is_empty() {
            return Ok(None);
        }

        rates.sort_unstable();
        Ok(Some(
            BAND_SHARES.map(|share| rates[(rates.len() - 1) * share / 100].max(1)),
        ))
    })
    .await
}

/// Who else trades within a citizen's walk of a parcel's door, independents included.
async fn rivals(parcel: &Parcel) -> laravel::Result<Vec<(Concept, usize)>> {
    let seed = laravel::config().section::<Sim>().seed();
    let columns = i64::from(CityConfig::crumbtown(seed).columns);
    let blocks = |door: u16| {
        let (door, here) = (i64::from(door), parcel.door);
        (door % columns - here % columns).abs() + (door / columns - here / columns).abs()
    };

    let mut counts = [0_usize; 5];
    for shop in shops::trading(seed).await? {
        if i64::from(shop.parcel) != parcel.number && blocks(shop.door) <= RIVAL_BLOCKS {
            counts[shop.concept as usize] += 1;
        }
    }

    Ok(city_sim::shops::Concept::ALL
        .into_iter()
        .zip(counts)
        .filter(|&(_, count)| count > 0)
        .map(|(concept, count)| (concept.into(), count))
        .collect())
}

/// What a surveyor charges to count a parcel's door: a day of its rent.
pub const fn fee(parcel: &Parcel) -> i64 {
    parcel.market_rent
}

async fn count_for(parcel: &Parcel, survey: &Survey) -> laravel::Result<Count> {
    let mut hours = vec![0; 24];
    for counted in passers_since(parcel.door, survey.hour - 24, survey.hour).await? {
        hours[counted.hour.rem_euclid(24) as usize] = counted.count;
    }

    Ok(Count {
        taken: survey
            .created_at
            .in_tz(&laravel::config().section::<Sim>().timezone)?
            .strftime("%b %-d")
            .to_string(),
        hours,
    })
}

/// Pay a surveyor for the exact count of the last day's passers-by at a parcel's door. Buying
/// again brings the count up to date.
pub async fn commission(user: &User, parcel: &Parcel) -> laravel::Result<Result<(), Refusal>> {
    let hour = hour_now()?;
    if passers_since(parcel.door, hour - 24, hour).await?.is_empty() {
        return Ok(Err(Refusal::NothingCounted));
    }

    db::transaction(async |_| {
        let mut user = User::locked(user.id).await?;
        if user.cash < fee(parcel) {
            return Ok(Err(Refusal::CannotAffordSurvey));
        }

        LedgerEntry::post(&mut user, None, Reason::Survey, -fee(parcel)).await?;
        Survey::query()
            .filter(Survey::user_id.eq(user.id) & Survey::parcel_id.eq(parcel.id))
            .delete()
            .await?;
        create!(Survey {
            user_id: user.id,
            parcel_id: parcel.id,
            hour,
        })
        .await?;

        Ok(Ok(()))
    })
    .await
}
