//! The street network, laid out the way a city is planned: a river first, then a highway and a
//! grid of arterials and collectors, then local streets that thin out toward the edge of town,
//! and a stadium on a superblock of its own beside the interchange.

use crate::rng::SplitMix64;

/// Positions and lengths are integers in 1/256 m.
pub const UNITS_PER_M: u32 = 256;
pub const MAX_OUT_EDGES: usize = 4;
pub const NO_EDGE: u16 = u16::MAX;

const PACK_MAGIC: &[u8; 4] = b"CITY";
const PACK_VERSION: u16 = 2;

/// Grids with fewer blocks than this on a side are plain streets: no river and no stadium.
const LANDMARK_BLOCKS: u16 = 9;
/// Only a city this many blocks across is given a highway.
const HIGHWAY_BLOCKS: u16 = 32;
/// Every eighth street is an arterial and every fourth a collector, as a planner would space them.
const ARTERIAL_EVERY: u16 = 8;
const COLLECTOR_EVERY: u16 = 4;
/// How far inside the stadium its gate stands from the street that leads to it.
const STADIUM_GATE_M: u32 = 30;
pub const STADIUM_BLOCKS: u16 = 2;

/// The river's course is a smooth curve through one point every this many blocks.
const RIVER_KNOT_BLOCKS: f64 = 7.0;
const RIVER_STEP_M: f64 = 16.0;
/// How far the river runs on past the city's west and east edges.
pub const RIVER_MOUTH_M: f64 = 160.0;
/// From the water's edge to the middle of the street along the embankment.
pub const RIVER_BANK_M: f64 = 7.2;
/// Streets beyond the middle of town swing gently off the grid, over this many blocks.
const WARP_BLOCKS: u16 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CityConfig {
    pub seed: u64,
    pub columns: u16,
    pub rows: u16,
    pub block_m: u16,
    /// How far an intersection may sit from its grid position, on each axis.
    pub jitter_m: u16,
    /// Share of local streets closed in the middle of town, beyond those needed to keep the city
    /// connected. Three times as many are closed at its edge.
    pub closed_street_percent: u8,
}

impl CityConfig {
    /// The launch city: 4,096 intersections across roughly 4 km × 4 km.
    pub const fn crumbtown(seed: u64) -> Self {
        Self {
            seed,
            columns: 64,
            rows: 64,
            block_m: 64,
            jitter_m: 5,
            closed_street_percent: 10,
        }
    }

    pub const fn small(seed: u64) -> Self {
        Self {
            columns: 12,
            rows: 12,
            ..Self::crumbtown(seed)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node {
    pub x: u32,
    pub y: u32,
}

/// One direction of a street. Its opposite direction is the edge at `index ^ 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    pub from: u16,
    pub to: u16,
    pub len: u16,
}

/// What a street is for, which decides how wide it is and what may be built along it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Road {
    Local,
    Collector,
    Arterial,
    Highway,
}

impl Road {
    /// From the middle of the road to the back of its kerb.
    pub const fn half_width_m(self) -> f64 {
        match self {
            Self::Local => 5.0,
            Self::Collector => 6.5,
            Self::Arterial => 9.0,
            Self::Highway => 14.0,
        }
    }
}

/// One point along the middle of the river, with half the water's width there, in units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    pub x: i32,
    pub y: i32,
    pub half: u32,
}

/// Where a place stands in relation to the river.
#[derive(Debug, Clone, Copy)]
pub struct Bank {
    /// Metres from the middle of the river: negative on its north side, positive on its south.
    pub offset: f64,
    /// Half the width of the water abreast of the place, in metres.
    pub half: f64,
    /// How steeply the river is running south as it goes east.
    pub slope: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct City {
    pub config: CityConfig,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Each node's outgoing edges, filled from slot 0, padded with [`NO_EDGE`].
    pub out_edges: Vec<[u16; MAX_OUT_EDGES]>,
    /// The class of each street: of the pair of edges at twice its index.
    pub roads: Vec<Road>,
    /// The middle of the river from beyond the west edge to beyond the east. Empty when the city
    /// has no river.
    pub river: Vec<Reach>,
    /// The first column and row of the blocks the stadium stands on.
    pub stadium: Option<(u16, u16)>,
    /// The row and the column of intersections the highway runs along.
    pub highway: Option<(u16, u16)>,
}

impl City {
    /// # Panics
    ///
    /// Panics when the grid has fewer than two intersections, more than `u16` can index, or
    /// blocks too long for a street's length to fit in `u16`.
    pub fn generate(config: CityConfig) -> Self {
        let node_count = usize::from(config.columns) * usize::from(config.rows);
        assert!(node_count >= 2, "a city needs at least two intersections");
        assert!(node_count < usize::from(u16::MAX), "intersections are indexed by u16");
        assert!(
            (u32::from(config.block_m) + 2 * u32::from(config.jitter_m)) * UNITS_PER_M * 3 < u32::from(u16::MAX),
            "a street's length must fit in u16"
        );
        assert!(
            config.jitter_m * 2 < config.block_m,
            "jitter must not let intersections cross"
        );

        let mut rng = SplitMix64::new(config.seed);
        let plan = Plan::survey(&config, &mut rng);
        let mut nodes = place_nodes(&config, &plan, &mut rng);
        if let Some((gate, street)) = plan.stadium_gate(&config) {
            let street = nodes[usize::from(street)];
            nodes[usize::from(gate)] = Node {
                x: street.x,
                y: street.y - STADIUM_GATE_M * UNITS_PER_M,
            };
        }
        let south: Vec<bool> = nodes
            .iter()
            .map(|&node| bank(&plan.river, metres(node)).is_some_and(|bank| bank.offset > 0.0))
            .collect();
        let streets = open_streets(&config, &plan, &south, &mut rng);

        let mut edges = Vec::with_capacity(streets.len() * 2);
        let mut out_edges = vec![[NO_EDGE; MAX_OUT_EDGES]; node_count];
        for &(a, b, _) in &streets {
            let len = distance(nodes[usize::from(a)], nodes[usize::from(b)]);
            for (from, to) in [(a, b), (b, a)] {
                let slot = out_edges[usize::from(from)]
                    .iter_mut()
                    .find(|slot| **slot == NO_EDGE)
                    .expect("a grid intersection has at most four streets");
                *slot = u16::try_from(edges.len()).expect("edges are indexed by u16");
                edges.push(Edge { from, to, len });
            }
        }

        Self {
            config,
            nodes,
            edges,
            out_edges,
            roads: streets.into_iter().map(|(_, _, road)| road).collect(),
            river: plan.river,
            stadium: plan.stadium,
            highway: plan.highway,
        }
    }

    /// Where a place, in metres from the city's north-west corner, stands by the river.
    pub fn bank(&self, at: [f64; 2]) -> Option<Bank> {
        bank(&self.river, at)
    }

    /// Whether the river runs through the block at this column and row of blocks.
    pub fn is_water(&self, column: u16, row: u16) -> bool {
        let south = |column, row| {
            self.bank(metres(self.nodes[usize::from(self.node_at(column, row))]))
                .is_some_and(|bank| bank.offset > 0.0)
        };
        let corners = [
            south(column, row),
            south(column + 1, row),
            south(column, row + 1),
            south(column + 1, row + 1),
        ];
        corners.contains(&true) && corners.contains(&false)
    }

    /// Whether the block is part of the stadium.
    pub fn is_stadium(&self, column: u16, row: u16) -> bool {
        on_stadium(self.stadium, column, row)
    }

    /// The intersection inside the stadium, where its crowd gathers.
    pub fn stadium_gate(&self) -> Option<u16> {
        self.stadium.map(|(column, row)| self.node_at(column + 1, row + 1))
    }

    /// The class of the street an edge is one direction of.
    pub fn road(&self, edge: u16) -> Road {
        self.roads[usize::from(edge / 2)]
    }

    /// Changes whenever the streets do, so that saved worlds are never resumed in another city.
    pub fn fingerprint(&self) -> u64 {
        self.to_bytes().iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }

    pub fn out_edge(&self, node: u16, slot: u8) -> u16 {
        self.out_edges[usize::from(node)][usize::from(slot)]
    }

    pub fn grid_position(&self, node: u16) -> (u16, u16) {
        (node % self.config.columns, node / self.config.columns)
    }

    pub fn node_at(&self, column: u16, row: u16) -> u16 {
        row * self.config.columns + column
    }

    /// The compact form shipped to browsers: little-endian header, nodes, edges, out-edge table,
    /// one class per street padded to four bytes, then the river's reaches behind their count.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(32 + self.nodes.len() * 16 + self.edges.len() * 7 + self.river.len() * 12);
        bytes.extend_from_slice(PACK_MAGIC);
        bytes.extend_from_slice(&PACK_VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.config.columns.to_le_bytes());
        bytes.extend_from_slice(&self.config.rows.to_le_bytes());
        bytes.extend_from_slice(&[0; 2]);
        bytes.extend_from_slice(&self.config.seed.to_le_bytes());
        bytes.extend_from_slice(&u32::try_from(self.edges.len()).unwrap_or(u32::MAX).to_le_bytes());

        for node in &self.nodes {
            bytes.extend_from_slice(&node.x.to_le_bytes());
            bytes.extend_from_slice(&node.y.to_le_bytes());
        }
        for edge in &self.edges {
            bytes.extend_from_slice(&edge.from.to_le_bytes());
            bytes.extend_from_slice(&edge.to.to_le_bytes());
            bytes.extend_from_slice(&edge.len.to_le_bytes());
        }
        for slots in &self.out_edges {
            for slot in slots {
                bytes.extend_from_slice(&slot.to_le_bytes());
            }
        }
        bytes.extend(self.roads.iter().map(|&road| road as u8));
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        bytes.extend_from_slice(&u32::try_from(self.river.len()).unwrap_or(u32::MAX).to_le_bytes());
        for reach in &self.river {
            bytes.extend_from_slice(&reach.x.to_le_bytes());
            bytes.extend_from_slice(&reach.y.to_le_bytes());
            bytes.extend_from_slice(&reach.half.to_le_bytes());
        }
        bytes
    }
}

fn metres(node: Node) -> [f64; 2] {
    [
        f64::from(node.x) / f64::from(UNITS_PER_M),
        f64::from(node.y) / f64::from(UNITS_PER_M),
    ]
}

// Only arithmetic and square roots from here down: they give the same city on every machine,
// which the fingerprint and the survey of parcels both rely on.

fn bank(river: &[Reach], at: [f64; 2]) -> Option<Bank> {
    let unit = f64::from(UNITS_PER_M);
    let first = river.first()?;
    let along = ((at[0] - f64::from(first.x) / unit) / RIVER_STEP_M).clamp(0.0, (river.len() - 2) as f64);
    let index = along as usize;
    let (west, east) = (river[index], river[index + 1]);
    let part = along - index as f64;
    let middle = (f64::from(west.y) + f64::from(east.y - west.y) * part) / unit;
    let half = (f64::from(west.half) + (f64::from(east.half) - f64::from(west.half)) * part) / unit;
    let slope = f64::from(east.y - west.y) / unit / RIVER_STEP_M;

    Some(Bank {
        offset: (at[1] - middle) / (1.0 + slope * slope).sqrt(),
        half,
        slope,
    })
}

/// A smooth curve through four evenly spaced values, between the second and the third.
fn curve(through: &[f64], part: f64) -> f64 {
    let [a, b, c, d] = [through[0], through[1], through[2], through[3]];
    0.5 * (2.0 * b
        + (c - a) * part
        + (2.0 * a - 5.0 * b + 4.0 * c - d) * part * part
        + (3.0 * b - a - 3.0 * c + d) * part * part * part)
}

fn place_nodes(config: &CityConfig, plan: &Plan, rng: &mut SplitMix64) -> Vec<Node> {
    let block = f64::from(config.block_m);
    let jitter = u64::from(config.jitter_m) * u64::from(UNITS_PER_M);
    let warp = Warp::new(config, rng);

    let mut places = Vec::with_capacity(usize::from(config.columns) * usize::from(config.rows));
    for row in 0..config.rows {
        for column in 0..config.columns {
            let mut jittered = |grid: u16| {
                let offset = if jitter == 0 { 0 } else { rng.below(jitter * 2 + 1) };
                f64::from(grid) * block + offset as f64 / f64::from(UNITS_PER_M)
            };
            let [east, south] = warp.at(config, column, row);
            places.push([jittered(column) + east, jittered(row) + south]);
        }
    }

    // Streets make room for the river: on each street that meets it, the last intersection on
    // either side stands on the embankment, and those behind close up a little toward it.
    for column in 0..config.columns {
        let node = |row: u16| usize::from(row) * usize::from(config.columns) + usize::from(column);
        let north_bank = (0..config.rows)
            .take_while(|&row| bank(&plan.river, places[node(row)]).is_some_and(|bank| bank.offset <= 0.0))
            .last();
        for row in 0..config.rows {
            let Some(here) = bank(&plan.river, places[node(row)]) else {
                continue;
            };
            let protected = plan.stadium.is_some_and(|(first_column, first_row)| {
                (first_column..=first_column + STADIUM_BLOCKS).contains(&column)
                    && (first_row..=first_row + STADIUM_BLOCKS).contains(&row)
            });
            let embankment = here.half + RIVER_BANK_M;
            let reach = embankment * 4.0;
            let away = here.offset.abs();
            if protected || away >= reach {
                continue;
            }
            let on_bank = north_bank.is_some_and(|north| row == north || row == north + 1);
            let wanted = if on_bank {
                embankment
            } else {
                embankment + away * (1.0 - embankment / reach)
            };
            let side = if here.offset > 0.0 { 1.0 } else { -1.0 };
            let level = (1.0 + here.slope * here.slope).sqrt();
            let place = &mut places[node(row)];
            place[0] += -here.slope / level * side * (wanted - away);
            place[1] += 1.0 / level * side * (wanted - away);
        }
    }

    places
        .into_iter()
        .map(|[x, y]| Node {
            x: (x.max(0.0) * f64::from(UNITS_PER_M)) as u32,
            y: (y.max(0.0) * f64::from(UNITS_PER_M)) as u32,
        })
        .collect()
}

/// A slow drift off the grid, nothing in the middle of town and most at its edge, so that the
/// outer streets curve the way streets laid out one subdivision at a time do.
struct Warp {
    across: usize,
    drift: Vec<[f64; 2]>,
}

impl Warp {
    fn new(config: &CityConfig, rng: &mut SplitMix64) -> Self {
        let across = usize::from(config.columns / WARP_BLOCKS) + 2;
        let down = usize::from(config.rows / WARP_BLOCKS) + 2;
        let mut toss = || rng.below(2001) as f64 / 1000.0 - 1.0;
        Self {
            across,
            drift: (0..across * down).map(|_| [toss(), toss()]).collect(),
        }
    }

    fn at(&self, config: &CityConfig, column: u16, row: u16) -> [f64; 2] {
        if config.columns <= LANDMARK_BLOCKS || config.rows <= LANDMARK_BLOCKS {
            return [0.0; 2];
        }
        let outward = outskirts(config, column, row);
        let strength = f64::from(config.block_m) * 0.42 * ((outward - 0.2) / 0.5).clamp(0.0, 1.0);

        let (x, y) = (
            f64::from(column) / f64::from(WARP_BLOCKS),
            f64::from(row) / f64::from(WARP_BLOCKS),
        );
        let (cell_x, cell_y) = (x as usize, y as usize);
        let ease = |part: f64| part * part * (3.0 - 2.0 * part);
        let (part_x, part_y) = (ease(x - cell_x as f64), ease(y - cell_y as f64));
        let corner = |dx: usize, dy: usize| self.drift[(cell_y + dy) * self.across + cell_x + dx];
        let blend = |axis: usize| {
            let north = corner(0, 0)[axis] + (corner(1, 0)[axis] - corner(0, 0)[axis]) * part_x;
            let south = corner(0, 1)[axis] + (corner(1, 1)[axis] - corner(0, 1)[axis]) * part_x;
            (north + (south - north) * part_y) * strength
        };
        [blend(0), blend(1)]
    }
}

/// How far out of town an intersection is: 0 in the middle, 1 at the edge.
fn outskirts(config: &CityConfig, column: u16, row: u16) -> f64 {
    let from_middle = |at: u16, count: u16| {
        let middle = f64::from(count - 1) / 2.0;
        (f64::from(at) - middle).abs() / middle
    };
    from_middle(column, config.columns).max(from_middle(row, config.rows))
}

/// What is decided before any street is laid: the river's course, the highway's line and the
/// stadium's site.
struct Plan {
    river: Vec<Reach>,
    stadium: Option<(u16, u16)>,
    highway: Option<(u16, u16)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// May be closed.
    Open,
    /// Never closed: anything busier than a local street, a bridge, the stadium's approach.
    Kept,
    /// Never built: across the river, under the stands, or onto the highway between junctions.
    Gone,
}

impl Plan {
    fn survey(config: &CityConfig, rng: &mut SplitMix64) -> Self {
        let (columns, rows) = (config.columns - 1, config.rows - 1);
        if columns < LANDMARK_BLOCKS || rows < LANDMARK_BLOCKS {
            return Self {
                river: Vec::new(),
                stadium: None,
                highway: None,
            };
        }

        // The highway takes the line of an arterial north of the middle of town and of another to
        // its east, and the stadium stands in the angle of their interchange.
        let on_arterial = |line: u16| line / ARTERIAL_EVERY * ARTERIAL_EVERY + ARTERIAL_EVERY / 2;
        let highway = (columns >= HIGHWAY_BLOCKS && rows >= HIGHWAY_BLOCKS)
            .then(|| (on_arterial(config.rows * 5 / 16), on_arterial(config.columns * 11 / 16)));
        let stadium = highway.map_or((columns * 23 / 32, rows / 4), |(row, column)| (column + 1, row + 1));

        Self {
            river: river_course(config, stadium, rng),
            stadium: Some(stadium),
            highway,
        }
    }

    /// The intersection in the middle of the stadium and the one its only street leads to.
    fn stadium_gate(&self, config: &CityConfig) -> Option<(u16, u16)> {
        let (column, row) = self.stadium?;
        let gate = (row + 1) * config.columns + column + 1;
        Some((gate, gate + config.columns))
    }

    /// The class of every street along one row or column of intersections.
    fn line(&self, index: u16, runs_east: bool) -> Road {
        let highway = self
            .highway
            .is_some_and(|(row, column)| index == if runs_east { row } else { column });
        if highway {
            Road::Highway
        } else if index % ARTERIAL_EVERY == ARTERIAL_EVERY / 2 {
            Road::Arterial
        } else if index.is_multiple_of(COLLECTOR_EVERY) {
            Road::Collector
        } else {
            Road::Local
        }
    }

    fn street(&self, config: &CityConfig, south: &[bool], a: u16, b: u16) -> (Fate, Road) {
        if let Some((gate, street)) = self.stadium_gate(config)
            && (a == gate || b == gate)
        {
            let fate = if (a, b) == (gate, street) {
                Fate::Kept
            } else {
                Fate::Gone
            };
            return (fate, Road::Local);
        }

        let (column, row) = (a % config.columns, a / config.columns);
        let runs_east = b == a + 1;
        let road = self.line(if runs_east { row } else { column }, runs_east);

        if south[usize::from(a)] != south[usize::from(b)] {
            let bridge = !runs_east && road >= Road::Arterial;
            return (if bridge { Fate::Kept } else { Fate::Gone }, road);
        }
        // A highway is joined only where an arterial meets it.
        if let Some((highway_row, highway_column)) = self.highway {
            let meets_row = !runs_east && (row == highway_row || row + 1 == highway_row);
            let meets_column = runs_east && (column == highway_column || column + 1 == highway_column);
            if (meets_row || meets_column) && road < Road::Arterial {
                return (Fate::Gone, road);
            }
        }

        (if road == Road::Local { Fate::Open } else { Fate::Kept }, road)
    }
}

/// A river from beyond the west edge to beyond the east, winding either side of a line a little
/// south of the middle of town, wider in some reaches than in others.
fn river_course(config: &CityConfig, stadium: (u16, u16), rng: &mut SplitMix64) -> Vec<Reach> {
    let block = f64::from(config.block_m);
    let rows = f64::from(config.rows - 1);
    let line = (rows * 9.0 / 16.0).floor() + 0.5;
    // It keeps clear of the stadium and of the street that leads to it.
    let room = line - f64::from(stadium.1 + STADIUM_BLOCKS) - 1.5;
    let wander = (rows / 20.0).min(room).max(0.0);

    let spacing = RIVER_KNOT_BLOCKS * block;
    let length = f64::from(config.columns - 1) * block + 2.0 * RIVER_MOUTH_M;
    let knots = (length / spacing) as usize + 4;
    let mut toss = |from: f64, to: f64| from + (to - from) * rng.below(1001) as f64 / 1000.0;
    let course: Vec<[f64; 2]> = (0..knots)
        .map(|_| [(line + toss(-wander, wander)) * block, toss(30.0, 46.0)])
        .collect();

    let unit = f64::from(UNITS_PER_M);
    (0..=(length / RIVER_STEP_M) as usize + 1)
        .map(|step| {
            let run = step as f64 * RIVER_STEP_M;
            let knot = (run / spacing) as usize;
            let part = run / spacing - knot as f64;
            let through = |axis: usize| -> Vec<f64> { course[knot..knot + 4].iter().map(|knot| knot[axis]).collect() };
            Reach {
                x: ((run - RIVER_MOUTH_M) * unit) as i32,
                y: (curve(&through(0), part) * unit) as i32,
                half: (curve(&through(1), part) * unit) as u32,
            }
        })
        .collect()
}

fn on_stadium(stadium: Option<(u16, u16)>, column: u16, row: u16) -> bool {
    stadium.is_some_and(|(first_column, first_row)| {
        (first_column..first_column + STADIUM_BLOCKS).contains(&column)
            && (first_row..first_row + STADIUM_BLOCKS).contains(&row)
    })
}

/// A random spanning tree keeps every intersection reachable; the remaining local streets are
/// then closed at random, more of them the further out of town they are.
fn open_streets(config: &CityConfig, plan: &Plan, south: &[bool], rng: &mut SplitMix64) -> Vec<(u16, u16, Road)> {
    let mut candidates = Vec::new();
    for row in 0..config.rows {
        for column in 0..config.columns {
            let node = row * config.columns + column;
            for next in [
                (column + 1 < config.columns).then_some(node + 1),
                (row + 1 < config.rows).then_some(node + config.columns),
            ]
            .into_iter()
            .flatten()
            {
                let (fate, road) = plan.street(config, south, node, next);
                if fate != Fate::Gone {
                    candidates.push((node, next, road, fate));
                }
            }
        }
    }
    for index in (1..candidates.len()).rev() {
        candidates.swap(index, rng.below(index as u64 + 1) as usize);
    }
    // Busier streets are laid first, so that the tree which keeps the city whole is made of them
    // wherever it can be.
    candidates.sort_by_key(|&(_, _, _, fate)| fate != Fate::Kept);

    let mut districts = DisjointSet::new(usize::from(config.columns) * usize::from(config.rows));
    let mut streets: Vec<_> = candidates
        .into_iter()
        .filter(|&(a, b, _, fate)| {
            let joins_districts = districts.union(usize::from(a), usize::from(b));
            let (column, row) = (a % config.columns, a / config.columns);
            let closed = f64::from(config.closed_street_percent) * (1.0 + 2.0 * outskirts(config, column, row));
            joins_districts || fate == Fate::Kept || (rng.below(100) as f64) >= closed.min(90.0)
        })
        .map(|(a, b, road, _)| (a, b, road))
        .collect();
    streets.sort_unstable();
    streets
}

fn distance(a: Node, b: Node) -> u16 {
    let dx = u64::from(a.x.abs_diff(b.x));
    let dy = u64::from(a.y.abs_diff(b.y));
    u16::try_from((dx * dx + dy * dy).isqrt().max(1)).expect("validated when the city is generated")
}

struct DisjointSet(Vec<usize>);

impl DisjointSet {
    fn new(len: usize) -> Self {
        Self((0..len).collect())
    }

    fn find(&mut self, mut item: usize) -> usize {
        while self.0[item] != item {
            self.0[item] = self.0[self.0[item]];
            item = self.0[item];
        }
        item
    }

    /// Returns whether the two items were in different sets.
    fn union(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a] = b;
        a != b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_builds_the_same_city() {
        assert_eq!(
            City::generate(CityConfig::small(7)),
            City::generate(CityConfig::small(7))
        );
        assert_ne!(
            City::generate(CityConfig::small(7)),
            City::generate(CityConfig::small(8))
        );
    }

    #[test]
    fn every_intersection_is_reachable() {
        for config in (0..60)
            .map(CityConfig::small)
            .chain([CityConfig::crumbtown(1), CityConfig::crumbtown(77)])
        {
            assert_all_reachable(&City::generate(CityConfig {
                closed_street_percent: 60,
                ..config
            }));
        }
    }

    fn south_of_the_river(city: &City, node: u16) -> bool {
        city.bank(metres(city.nodes[usize::from(node)])).unwrap().offset > 0.0
    }

    #[test]
    fn only_arterial_bridges_cross_the_river() {
        let city = City::generate(CityConfig::crumbtown(1));
        assert!(!city.river.is_empty());

        let mut bridges = 0;
        for (street, edge) in city.edges.iter().step_by(2).enumerate() {
            if south_of_the_river(&city, edge.from) != south_of_the_river(&city, edge.to) {
                assert!(city.roads[street] >= Road::Arterial);
                assert_eq!(edge.from.abs_diff(edge.to), 64, "bridges run north to south");
                bridges += 1;
            }
        }
        assert_eq!(bridges, 8);
    }

    #[test]
    fn no_intersection_stands_in_the_water() {
        for seed in [1, 2, 3, 77] {
            let city = City::generate(CityConfig::crumbtown(seed));
            for &node in &city.nodes {
                let bank = city.bank(metres(node)).unwrap();
                assert!(bank.offset.abs() > bank.half + 3.0, "seed {seed}: {bank:?}");
            }
        }
    }

    #[test]
    fn the_highway_is_joined_only_by_arterials() {
        let city = City::generate(CityConfig::crumbtown(1));
        let (row, column) = city.highway.unwrap();

        let mut junctions = 0;
        for (street, edge) in city.edges.iter().step_by(2).enumerate() {
            let on_highway = |node: u16| {
                let (at_column, at_row) = city.grid_position(node);
                at_row == row || at_column == column
            };
            if city.roads[street] == Road::Highway {
                assert!(on_highway(edge.from) && on_highway(edge.to));
            } else if on_highway(edge.from) != on_highway(edge.to) {
                assert_eq!(city.roads[street], Road::Arterial);
                junctions += 1;
            }
        }
        assert!(junctions > 20, "{junctions}");
        assert_eq!(city.roads.len() * 2, city.edges.len());
    }

    #[test]
    fn one_street_leads_into_the_stadium() {
        for config in [CityConfig::crumbtown(1), CityConfig::small(5)] {
            let city = City::generate(config);
            let gate = city.stadium_gate().unwrap();
            let (column, row) = city.stadium.unwrap();

            let streets: Vec<_> = city.out_edges[usize::from(gate)]
                .iter()
                .filter(|&&edge| edge != NO_EDGE)
                .collect();
            assert_eq!(streets.len(), 1);
            assert_eq!(
                city.edges[usize::from(*streets[0])].to,
                city.node_at(column + 1, row + 2)
            );
            assert!(!south_of_the_river(&city, city.node_at(column + 1, row + 2)));
        }
    }

    #[test]
    fn a_tiny_grid_is_plain_streets() {
        let city = City::generate(CityConfig {
            columns: 6,
            rows: 6,
            ..CityConfig::small(3)
        });
        assert!(city.river.is_empty() && city.stadium.is_none() && city.highway.is_none());
    }

    #[test]
    fn the_fingerprint_follows_the_streets() {
        let city = City::generate(CityConfig::small(7));
        assert_eq!(city.fingerprint(), City::generate(CityConfig::small(7)).fingerprint());
        assert_ne!(city.fingerprint(), City::generate(CityConfig::small(8)).fingerprint());
    }

    fn assert_all_reachable(city: &City) {
        let mut reached = vec![false; city.nodes.len()];
        let mut frontier = vec![0u16];
        reached[0] = true;
        while let Some(node) = frontier.pop() {
            for &edge in city.out_edges[usize::from(node)]
                .iter()
                .filter(|&&edge| edge != NO_EDGE)
            {
                let next = city.edges[usize::from(edge)].to;
                if !std::mem::replace(&mut reached[usize::from(next)], true) {
                    frontier.push(next);
                }
            }
        }

        let stranded = reached.iter().filter(|&&reached| !reached).count();
        assert_eq!(stranded, 0, "seed {}", city.config.seed);
    }

    #[test]
    fn streets_come_in_opposite_pairs() {
        let city = City::generate(CityConfig::small(11));

        for pair in city.edges.chunks(2) {
            assert_eq!((pair[0].from, pair[0].to), (pair[1].to, pair[1].from));
            assert_eq!(pair[0].len, pair[1].len);
            assert!(pair[0].len > 0);
        }
    }

    #[test]
    fn the_city_pack_has_the_documented_size() {
        let city = City::generate(CityConfig::small(1));

        assert_eq!(
            city.to_bytes().len(),
            24 + city.nodes.len() * 8
                + city.edges.len() * 6
                + city.nodes.len() * 8
                + (city.edges.len() / 2).next_multiple_of(4)
                + 4
                + city.river.len() * 12
        );
    }
}
