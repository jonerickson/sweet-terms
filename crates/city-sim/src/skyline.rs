//! Everything standing on the city's blocks, and what in it can be leased.
//!
//! The skyline is grown from the street network alone. Its geometry is for looking at, so it uses
//! floating point freely; nothing a client must agree on bit-for-bit depends on it. Which lots are
//! parcels, and their kinds and tiers, are decided by integer hashes.
//!
//! Layout as shipped to browsers, little-endian: `"LOTS"`, version `u16`, two bytes of padding,
//! flat count `u32`, structure count `u32`, total count `u32`, parcel count `u32`; then twelve
//! `f32` for each flat and box, exactly as the shaders read them; then per parcel the flat or box it
//! is `u32`, its door node `u16`, tier `u8` and kind `u8`.

use std::collections::HashMap;

use crate::city::{City, RIVER_BANK_M, Road, STADIUM_BLOCKS};
use crate::rng::mix;

pub const FLOATS_PER_BOX: usize = 12;

const MAGIC: &[u8; 4] = b"LOTS";
const VERSION: u16 = 2;

const UNITS_PER_M: f64 = 256.0;
/// Road half width plus pavement: how far a block's buildings stand back from the street centre line.
const SETBACK_M: f64 = 10.0;
/// From the kerb to the building line.
const PAVEMENT_M: f64 = 5.0;
/// Street trees stand in the pavement, between the kerb and the shopfronts.
const GAP_M: f64 = 1.1;
const FLOOR_M: f64 = 3.3;
const GROUND_FLOOR_M: f64 = 4.8;
const PARAPET_M: f64 = 1.7;
// Kinds of box, as the building shader knows them.
const BUILDING: f32 = 0.0;
const TREE: f32 = 1.0;
const PROP: f32 = 3.0;
const HOUSE: f32 = 4.0;
const ROOF: f32 = 5.0;
const SHED: f32 = 6.0;
const STAND: f32 = 7.0;
/// A vehicle below its windows, and its glass above them.
const BODY: f32 = 8.0;
const CABIN: f32 = 9.0;

// Kinds of flat, as the flats shader knows them.
const LAWN: f32 = 0.0;
const WATER: f32 = 1.0;
const PITCH: f32 = 2.0;
const YARD: f32 = 3.0;
const PLAZA: f32 = 4.0;
const ARENA: f32 = 5.0;

// Palette entries of the building shader beyond the eight fondant colours.
const BARK: f32 = 8.0;
const CONCRETE: f32 = 9.0;
const TANK: f32 = 10.0;
const TERRACOTTA: f32 = 11.0;
const SLATE: f32 = 12.0;
const BRICK: f32 = 13.0;
const TIN: f32 = 14.0;
const RUST: f32 = 15.0;
const STEEL: f32 = 16.0;
const SEATS: f32 = 17.0;
const FELT: f32 = 18.0;
const SAGE: f32 = 19.0;
/// Glows after dark.
const LAMP: f32 = 20.0;
const HELIPAD: f32 = 21.0;

/// What a tree is, where a box's palette entry would be: its crown is drawn as one of these.
const BROADLEAF: f32 = 0.0;
const CONIFER: f32 = 1.0;
const BLOSSOM: f32 = 2.0;
const GOLDEN: f32 = 3.0;
/// Conifers grow in stands about this far across.
const STAND_M: f64 = 170.0;
/// A vehicle's paint that is kept for school buses.
const BUS_YELLOW: f32 = 8.0;
/// How far the river lies below the streets; `DROP_M` in the flats shader.
const RIVER_DROP_M: f64 = 3.4;

const SKYLINE_SALT: u32 = 0x534B_594C;
/// About one building in town in twelve has a shopfront to let.
const PARCEL_ODDS: u32 = 28;
/// The straight lengths of steel that make up a bridge's arch.
const ARCH_LENGTHS: u32 = 24;
/// About one block of houses in twenty has a shop on its corner.
const STORE_ODDS: u32 = 20;
/// The carnival pier stands this far downstream of the highway's bridge, and reaches this share
/// of the way from the north bank to the middle of the river. `fleet.ts` steers boats round it
/// by the same two numbers.
const PIER_DOWNSTREAM_M: f64 = 120.0;
const PIER_REACH: f64 = 1.1;
/// Lamps stand along both embankments, this far apart.
const QUAY_LAMP_M: f64 = 30.0;

/// How desirable, and how dear, a parcel's location is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Tier {
    SideStreet = 0,
    MainStreet = 1,
    MarketSquare = 2,
}

/// What a parcel is. The first four trade from a counter under an awning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
    /// The ground floor of a building in town.
    Shopfront = 0,
    /// A small shop of its own among the houses.
    CornerStore = 1,
    /// A café in a park on the river.
    Pavilion = 2,
    /// A kiosk on the stadium's plaza.
    Concession = 3,
    /// The upper floors of a tower.
    Office = 4,
    /// A shed in the works.
    Warehouse = 5,
    /// Open hardstanding in the works.
    Yard = 6,
    /// The big store at one end of a shopping centre, with the car park at its door.
    Anchor = 7,
    /// One of the row of shops in a shopping centre or along a parade.
    MallUnit = 8,
}

impl Kind {
    pub const ALL: [Self; 9] = [
        Self::Shopfront,
        Self::CornerStore,
        Self::Pavilion,
        Self::Concession,
        Self::Office,
        Self::Warehouse,
        Self::Yard,
        Self::Anchor,
        Self::MallUnit,
    ];

    /// How a flat or box is marked as this kind of parcel; zero marks nothing to let.
    const fn mark(self) -> f32 {
        self as u8 as f32 + 1.0
    }
}

/// Something that can be leased.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parcel {
    /// The flat or box in the skyline that this parcel is.
    pub building: u32,
    /// The intersection customers arrive at.
    pub door: u16,
    pub tier: Tier,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skyline {
    /// Twelve numbers per flat or box.
    ///
    /// A flat is a patch of ground: its four corners (x, z each), then seed, kind, a detail of its
    /// kind (for water, which sides are banks) and its parcel mark.
    ///
    /// A box is centre x, z and long-axis direction; half extents, height and base height; seed,
    /// kind, palette entry and parcel mark.
    pub boxes: Vec<f32>,
    /// Water, lawns, yards and the pitch come first.
    pub flats: u32,
    /// Then buildings. Rooftop clutter, street furniture and parked cars follow and may be left
    /// undrawn, and last of all come the crowns of the trees, which are drawn in a way of their own.
    pub structures: u32,
    pub parcels: Vec<Parcel>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Land {
    Town,
    Park,
    Woods,
    Suburb,
    Terraces,
    Works,
    Mall,
    Parade,
    School,
    Fields,
    Civic,
    Campus,
    Hospital,
    /// The county fairground and the common are each four blocks, numbered west to east and
    /// then north to south.
    Fair(u32),
    Common(u32),
}

type Point = [f64; 2];

#[derive(Clone, Copy)]
struct Lot {
    centre: Point,
    along: Point,
    half_along: f64,
    half_across: f64,
}

impl Lot {
    /// Where a point is from the middle of this lot, in metres along and across it.
    fn local(&self, point: Point) -> [f64; 2] {
        let offset = [point[0] - self.centre[0], point[1] - self.centre[1]];
        [
            offset[0] * self.along[0] + offset[1] * self.along[1],
            offset[1] * self.along[0] - offset[0] * self.along[1],
        ]
    }

    /// A smaller lot with the same bearing, its centre moved by metres along and across this one.
    fn at(&self, along_m: f64, across_m: f64, half_along: f64, half_across: f64) -> Self {
        Self {
            centre: [
                self.centre[0] + self.along[0] * along_m - self.along[1] * across_m,
                self.centre[1] + self.along[1] * along_m + self.along[0] * across_m,
            ],
            along: self.along,
            half_along,
            half_across,
        }
    }
}

/// A block's four corners, with repeatable dice of its own.
struct Block {
    corners: [Point; 4],
    /// How far the building line stands in from the west, east, north and south, as shares of the block.
    inset: [f64; 4],
    seed: u32,
    index: u32,
}

impl Block {
    /// A repeatable number in 0..1 for one purpose.
    fn roll(&self, salt: u32) -> f64 {
        f64::from(self.dice(salt)) / 4_294_967_296.0
    }

    fn dice(&self, salt: u32) -> u32 {
        mix(self.seed, self.index, salt)
    }

    /// A point inside the building line, with `s` and `t` running 0..1 across the block.
    fn within(&self, s: f64, t: f64) -> Point {
        bilinear(
            &self.corners,
            self.inset[0] + s * (1.0 - self.inset[0] - self.inset[1]),
            self.inset[2] + t * (1.0 - self.inset[2] - self.inset[3]),
        )
    }

    /// The whole block inside its building line.
    fn ground(&self) -> [Point; 4] {
        [
            self.within(0.0, 0.0),
            self.within(1.0, 0.0),
            self.within(0.0, 1.0),
            self.within(1.0, 1.0),
        ]
    }

    /// The largest upright box that fits one lot of a block that is not quite a rectangle.
    fn lot(&self, s: [f64; 2], t: [f64; 2]) -> Lot {
        let mid = [f64::midpoint(s[0], s[1]), f64::midpoint(t[0], t[1])];
        let left = self.within(s[0], mid[1]);
        let right = self.within(s[1], mid[1]);
        let near = self.within(mid[0], t[0]);
        let far = self.within(mid[0], t[1]);

        // The lot's own long side is its axis, so sheds and roofs run the length of their plots
        // and a lean in the block costs as little of the lot as it can.
        let wide = [right[0] - left[0], right[1] - left[1]];
        let deep = [far[0] - near[0], far[1] - near[1]];
        let (long, short) = if wide[0].hypot(wide[1]) >= deep[0].hypot(deep[1]) {
            (wide, deep)
        } else {
            (deep, wide)
        };
        let span = long[0].hypot(long[1]);
        let along = [long[0] / span, long[1] / span];
        let across = (short[0] * -along[1] + short[1] * along[0]).abs();
        let skew = (short[0] * along[0] + short[1] * along[1]).abs();

        Lot {
            centre: self.within(mid[0], mid[1]),
            along,
            half_along: ((span - skew) / 2.0 - GAP_M).max(1.0),
            half_across: (across / 2.0 - GAP_M).max(1.0),
        }
    }
}

#[derive(Default)]
struct Builder {
    flats: Vec<f32>,
    structures: Vec<f32>,
    props: Vec<f32>,
    crowns: Vec<f32>,
    /// Parcels that are structures, numbered among the structures alone until the skyline is put together.
    parcels: Vec<Parcel>,
    /// Parcels that are flats.
    grounds: Vec<Parcel>,
}

/// How built-up the city is at each of its intersections, from 0 in the fields to 1 downtown.
pub fn density_at_nodes(city: &City) -> Vec<f64> {
    let extent = city.nodes.iter().map(|node| node.x.max(node.y)).max().unwrap_or(0);
    let centre = f64::from(extent) / 2.0;
    city.nodes
        .iter()
        .map(|node| {
            density([
                (f64::from(node.x) - centre) / UNITS_PER_M,
                (f64::from(node.y) - centre) / UNITS_PER_M,
            ])
        })
        .collect()
}

impl Skyline {
    pub fn generate(city: &City) -> Self {
        let extent = city.nodes.iter().map(|node| node.x.max(node.y)).max().unwrap_or(0);
        let centre = f64::from(extent) / 2.0;
        let metres = |node: u16| -> Point {
            let node = city.nodes[usize::from(node)];
            [
                (f64::from(node.x) - centre) / UNITS_PER_M,
                (f64::from(node.y) - centre) / UNITS_PER_M,
            ]
        };
        let seed = (city.config.seed as u32) ^ SKYLINE_SALT;
        let (columns, rows) = (city.config.columns, city.config.rows);

        let roads: HashMap<(u16, u16), Road> = city
            .edges
            .iter()
            .step_by(2)
            .zip(&city.roads)
            .map(|(street, &road)| ((street.from.min(street.to), street.from.max(street.to)), road))
            .collect();
        // A block's building line stands further back from a wider street.
        let back = |a: u16, b: u16| {
            roads
                .get(&(a, b))
                .map_or(SETBACK_M, |road| road.half_width_m() + PAVEMENT_M)
        };
        let wet = |column: u16, row: u16| column + 1 < columns && row + 1 < rows && city.is_water(column, row);

        let south_bank = |node: u16| {
            let node = city.nodes[usize::from(node)];
            city.bank([f64::from(node.x) / UNITS_PER_M, f64::from(node.y) / UNITS_PER_M])
                .is_some_and(|bank| bank.offset > 0.0)
        };
        // The middle of the river abreast of a place, the way across it to the south bank, and
        // half its width.
        let abreast = |x: f64| {
            let bank = city.bank([x + centre / UNITS_PER_M, 0.0])?;
            let level = bank.slope.hypot(1.0);
            let middle = [x, -bank.offset * level - centre / UNITS_PER_M];
            Some((middle, [-bank.slope / level, 1.0 / level], bank.half))
        };
        // The waterfront is where the highway crosses the river: a park in the corner the
        // bridge makes with the south bank, upstream, and a pier off the north bank, downstream.
        let crossing = city
            .edges
            .iter()
            .step_by(2)
            .zip(&city.roads)
            .find(|&(street, &road)| road == Road::Highway && south_bank(street.from) != south_bank(street.to))
            .map(|(street, _)| {
                if south_bank(street.to) {
                    (street.from, street.to)
                } else {
                    (street.to, street.from)
                }
            });
        let riverside_park = crossing.and_then(|(north, south)| {
            let (column, row) = city.grid_position(north);
            let column = column.checked_sub(1)?;
            let mut dry: Vec<u16> = [
                city.node_at(column, row),
                city.node_at(column, row + 1),
                city.node_at(column + 1, row + 1),
            ]
            .into_iter()
            .filter(|&node| south_bank(node) && node != south)
            .collect();
            // The corner on the embankment first, then the one behind it.
            dry.sort_by(|&a, &b| metres(a)[1].total_cmp(&metres(b)[1]));
            (dry.len() == 2).then(|| [metres(dry[0]), metres(south), metres(dry[1])])
        });

        let mut builder = Builder::default();
        for row in 0..rows.saturating_sub(1) {
            for column in 0..columns.saturating_sub(1) {
                let nodes = [
                    city.node_at(column, row),
                    city.node_at(column + 1, row),
                    city.node_at(column, row + 1),
                    city.node_at(column + 1, row + 1),
                ];
                let corners = nodes.map(metres);
                if wet(column, row) {
                    // The river's banks are grass down to the embankment, under trees wherever
                    // there is room between the embankment street and the streets behind it.
                    pave(&mut builder.flats, corners, [0.4, LAWN, 0.0, 0.0]);
                    let bank = Block {
                        corners,
                        inset: [0.0; 4],
                        seed,
                        index: u32::from(row) * u32::from(columns) + u32::from(column),
                    };
                    for tree in 0..40 {
                        let salt = 500 + tree * 4;
                        let spot = bank.within(0.14 + bank.roll(salt) * 0.72, 0.14 + bank.roll(salt + 1) * 0.72);
                        let dry = city
                            .bank([spot[0] + centre / UNITS_PER_M, spot[1] + centre / UNITS_PER_M])
                            .is_none_or(|river| river.offset.abs() > river.half + RIVER_BANK_M + 11.0);
                        if dry && !riverside_park.is_some_and(|park| inside(&park, spot)) {
                            builder.plant_tree(
                                spot,
                                [1.0, 0.0],
                                1.8 + bank.roll(salt + 2) * 1.4,
                                6.0 + bank.roll(salt + 3) * 5.0,
                                bank.roll(salt + 2),
                            );
                        }
                    }
                    continue;
                }
                if city.is_stadium(column, row) {
                    continue;
                }

                let width = f64::midpoint(distance(corners[0], corners[1]), distance(corners[2], corners[3]));
                let depth = f64::midpoint(distance(corners[0], corners[2]), distance(corners[1], corners[3]));
                let backs = [
                    back(nodes[0], nodes[2]) / width,
                    back(nodes[1], nodes[3]) / width,
                    back(nodes[0], nodes[1]) / depth,
                    back(nodes[2], nodes[3]) / depth,
                ];
                let block = Block {
                    corners,
                    inset: backs,
                    seed,
                    index: u32::from(row) * u32::from(columns) + u32::from(column),
                };
                let middle = block.within(0.5, 0.5);
                let density = density(middle);
                let tier = if density > 0.6 {
                    Tier::MarketSquare
                } else if density > 0.2 {
                    Tier::MainStreet
                } else {
                    Tier::SideStreet
                };
                let busiest = [
                    (nodes[0], nodes[1]),
                    (nodes[2], nodes[3]),
                    (nodes[0], nodes[2]),
                    (nodes[1], nodes[3]),
                ]
                .iter()
                .filter_map(|street| roads.get(street))
                .max()
                .copied()
                .unwrap_or(Road::Local);
                let from_middle = |at: u16, count: u16| {
                    let middle = f64::from(count - 2) / 2.0;
                    (f64::from(at) - middle).abs() / middle
                };
                let outskirts = from_middle(column, columns).max(from_middle(row, rows));
                let cluster = mix(seed, u32::from(row / 2) * 1024 + u32::from(column / 2), 11) % 100;
                let riverside = (column > 0 && wet(column - 1, row))
                    || wet(column + 1, row)
                    || (row > 0 && wet(column, row - 1))
                    || wet(column, row + 1);

                // The city is zoned the way a planner would zone it: what a block is for follows
                // from how central it is and from the roads that pass it.
                let planned = city.highway.is_some();
                let site = |column_32nds: u16, row_32nds: u16| (columns * column_32nds / 32, rows * row_32nds / 32);
                let on_site = |(first_column, first_row): (u16, u16), blocks: u16| {
                    (first_column..first_column + blocks).contains(&column)
                        && (first_row..first_row + blocks).contains(&row)
                };
                let quarter = |(first_column, first_row): (u16, u16)| {
                    on_site((first_column, first_row), 2)
                        .then(|| u32::from(column - first_column) + 2 * u32::from(row - first_row))
                };
                let land = if let Some(quarter) = quarter(site(27, 3)).filter(|_| planned) {
                    Land::Fair(quarter)
                } else if let Some(quarter) = quarter(site(12, 9)).filter(|_| planned) {
                    Land::Common(quarter)
                } else if planned && on_site((columns / 2 - 1, rows / 2 - 1), 1) {
                    Land::Civic
                } else if planned && on_site(site(7, 13), 2) {
                    Land::Campus
                } else if planned && on_site(site(19, 21), 1) {
                    Land::Hospital
                } else if busiest == Road::Highway && density < 0.45 {
                    // Nobody lives against a highway: it gets sheds, big stores and belts of trees.
                    match block.dice(6) % 4 {
                        0 | 1 => Land::Works,
                        2 => Land::Mall,
                        _ => Land::Woods,
                    }
                } else if density < 0.25 && works(middle) + f64::from(cluster) * 0.003 > 0.5 {
                    Land::Works
                } else if column % 8 == 0 && row % 8 == 0 && density < 0.5 {
                    // Each neighbourhood between the arterials has a school in the middle of it.
                    Land::School
                } else if block.dice(1) % 100 < if riverside { 24 } else { 9 } {
                    Land::Park
                } else if density > 0.16 {
                    Land::Town
                } else if column % 8 == 4 && row % 8 == 4 && block.dice(6) % 3 < 2 {
                    // Where two arterials cross, the corner is worth a shopping centre.
                    Land::Mall
                } else if busiest == Road::Arterial && block.dice(6) % 100 < 30 {
                    Land::Parade
                } else if outskirts > 0.87 {
                    // The edge of town is not built yet: fields and woods the city can grow into.
                    match block.dice(6) % 100 {
                        0..55 => Land::Fields,
                        55..72 => Land::Woods,
                        _ => Land::Suburb,
                    }
                } else if density > 0.11 {
                    Land::Terraces
                } else {
                    Land::Suburb
                };

                if !matches!(
                    land,
                    Land::Works | Land::Fields | Land::Woods | Land::Mall | Land::Fair(_)
                ) {
                    builder.line_street(&block, backs.map(|back| back * 0.72));
                }
                match land {
                    Land::Town => {
                        let district = mix(seed, u32::from(row / 5) * 1024 + u32::from(column / 5), 7) % 8;
                        // Shops gather along the main roads.
                        let odds = if busiest >= Road::Arterial {
                            PARCEL_ODDS / 2
                        } else {
                            PARCEL_ODDS
                        };
                        builder.build_block(&block, nodes, district, density, tier, odds);
                    }
                    Land::Park => builder.plant_park(&block, nodes, tier, riverside),
                    Land::Woods => {
                        builder.plant_park(&block, nodes, tier, false);
                        builder.plant_copse(&block, 200, 22);
                    }
                    Land::Suburb => builder.settle_block(&block, nodes, tier),
                    Land::Terraces => builder.build_terraces(&block, nodes, tier),
                    Land::Works => builder.build_works(&block, nodes, tier),
                    Land::Mall => builder.build_mall(&block, nodes, tier),
                    Land::Parade => builder.build_parade(&block, nodes, tier),
                    Land::School => builder.build_school(&block),
                    Land::Fields => builder.sow_fields(&block),
                    Land::Civic => builder.build_civic(&block),
                    Land::Campus => builder.build_campus(&block),
                    Land::Hospital => builder.build_hospital(&block),
                    Land::Fair(quarter) => builder.hold_fair(&block, nodes, tier, quarter),
                    Land::Common(quarter) => builder.lay_common(&block, nodes, tier, quarter),
                }
            }
        }

        if let (Some((column, row)), Some(gate)) = (city.stadium, city.stadium_gate()) {
            let corners = [
                city.node_at(column, row),
                city.node_at(column + STADIUM_BLOCKS, row),
                city.node_at(column, row + STADIUM_BLOCKS),
                city.node_at(column + STADIUM_BLOCKS, row + STADIUM_BLOCKS),
            ]
            .map(metres);
            let block = Block {
                corners,
                inset: [0.0; 4],
                seed,
                index: u32::from(row) * u32::from(columns) + u32::from(column),
            };
            builder.raise_stadium(&block, gate, density(block.within(0.5, 0.5)));
        }

        let place = |x: i32, y: i32| -> Point {
            [
                (f64::from(x) - centre) / UNITS_PER_M,
                (f64::from(y) - centre) / UNITS_PER_M,
            ]
        };
        // Each reach shares its ends with the reaches either side of it, so the river has no seams.
        let shores: Vec<[Point; 2]> = (0..city.river.len())
            .map(|index| {
                let reach = city.river[index];
                let before = city.river[index.saturating_sub(1)];
                let after = city.river[(index + 1).min(city.river.len() - 1)];
                let (west, east) = (place(before.x, before.y), place(after.x, after.y));
                let run = distance(west, east);
                let out = f64::from(reach.half) / UNITS_PER_M + RIVER_BANK_M;
                let south = [-(east[1] - west[1]) / run * out, (east[0] - west[0]) / run * out];
                let middle = place(reach.x, reach.y);
                [
                    [middle[0] - south[0], middle[1] - south[1]],
                    [middle[0] + south[0], middle[1] + south[1]],
                ]
            })
            .collect();
        for reach in shores.windows(2) {
            // Banked to the north and to the south; to west and east there is only more river.
            let corners = [reach[0][0], reach[1][0], reach[0][1], reach[1][1]];
            pave(&mut builder.flats, corners, [0.0, WATER, 3.0, 0.0]);
        }

        let mut bridges: Vec<(Point, Point, f64)> = Vec::new();
        for (street, &road) in city.edges.iter().step_by(2).zip(&city.roads) {
            if south_bank(street.from) != south_bank(street.to) {
                bridges.push((metres(street.from), metres(street.to), road.half_width_m()));
                let (from, to) = if south_bank(street.to) {
                    (metres(street.from), metres(street.to))
                } else {
                    (metres(street.to), metres(street.from))
                };
                let middle = [f64::midpoint(from[0], to[0]), f64::midpoint(from[1], to[1])];
                let river = city.bank([middle[0] + centre / UNITS_PER_M, middle[1] + centre / UNITS_PER_M]);
                let (offset, water) = river.map_or((0.0, 20.0), |river| (river.offset, river.half));
                builder.span_bridge(from, to, road.half_width_m(), -offset, water);
            }
        }

        // Everything on the waterfront is scenery added after the rest, so that it renumbers nothing.
        let pier = crossing.and_then(|(north, south)| {
            let x = f64::midpoint(metres(north)[0], metres(south)[0]) + PIER_DOWNSTREAM_M;
            let (middle, across, half) = abreast(x)?;
            let shore = Lot {
                centre: [middle[0] - across[0] * half, middle[1] - across[1] * half],
                along: across,
                half_along: 0.0,
                half_across: 0.0,
            };
            Some((shore, half * PIER_REACH))
        });
        if let Some((shore, reach)) = pier {
            builder.build_pier(&shore, reach);
        }
        if let Some(park) = riverside_park {
            builder.lay_riverside_park(park, seed);
        }

        let edge = centre / UNITS_PER_M - 40.0;
        let lamps = (edge * 2.0 / QUAY_LAMP_M) as u32;
        for lamp in 0..lamps {
            let x = -edge + (f64::from(lamp) + 0.5) * QUAY_LAMP_M;
            let Some((middle, across, half)) = abreast(x) else {
                continue;
            };
            for side in [-1.0, 1.0] {
                let out = side * (half + 1.3);
                let spot = [middle[0] + across[0] * out, middle[1] + across[1] * out];
                let on_a_bridge = bridges
                    .iter()
                    .any(|&(from, to, half_width)| from_line(from, to, spot) < half_width + 5.0);
                let at_the_pier = pier.is_some_and(|(shore, _)| distance(shore.centre, spot) < 12.0);
                if !on_a_bridge && !at_the_pier {
                    builder.stand_lamp(spot, across, 5.2);
                }
            }
        }

        builder.finish()
    }

    pub const fn total(&self) -> usize {
        self.boxes.len() / FLOATS_PER_BOX
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(24 + self.boxes.len() * 4 + self.parcels.len() * 8);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&[0; 2]);
        bytes.extend_from_slice(&self.flats.to_le_bytes());
        bytes.extend_from_slice(&self.structures.to_le_bytes());
        bytes.extend_from_slice(&(self.total() as u32).to_le_bytes());
        bytes.extend_from_slice(&(self.parcels.len() as u32).to_le_bytes());

        bytes.extend(self.boxes.iter().flat_map(|value| value.to_le_bytes()));
        for parcel in &self.parcels {
            bytes.extend_from_slice(&parcel.building.to_le_bytes());
            bytes.extend_from_slice(&parcel.door.to_le_bytes());
            bytes.extend_from_slice(&[parcel.tier as u8, parcel.kind as u8]);
        }
        bytes
    }
}

/// Three centres of gravity: downtown and two smaller high streets.
fn downtown(at: Point) -> f64 {
    (-(at[0].hypot(at[1]) / 620.0).powi(2)).exp()
        + 0.55 * (-((at[0] - 1050.0).hypot(at[1] + 800.0) / 380.0).powi(2)).exp()
        + 0.4 * (-((at[0] + 1200.0).hypot(at[1] - 600.0) / 320.0).powi(2)).exp()
}

/// How built-up a place is: the three centres, on a wide skirt that falls away slowly from the
/// middle of town, so that towers give way to mid-rise, then terraces, then houses.
fn density(at: Point) -> f64 {
    (downtown(at) + 0.3 * (-(at[0].hypot(at[1]) / 1300.0).powi(2)).exp()).min(1.0)
}

/// The docks downriver in the east, and the kiln yards in the north-west corner.
fn works(at: Point) -> f64 {
    (-((at[0] - 1400.0).hypot(at[1] - 420.0) / 520.0).powi(2)).exp()
        + (-((at[0] + 1500.0).hypot(at[1] + 1300.0) / 430.0).powi(2)).exp()
}

impl Builder {
    fn finish(self) -> Skyline {
        let flats = (self.flats.len() / FLOATS_PER_BOX) as u32;
        let structures = (self.structures.len() / FLOATS_PER_BOX) as u32;

        let mut boxes = self.flats;
        boxes.extend(self.structures);
        boxes.extend(self.props);
        boxes.extend(self.crowns);
        let mut parcels = self.parcels;
        for parcel in &mut parcels {
            parcel.building += flats;
        }
        parcels.extend(self.grounds);

        Skyline {
            boxes,
            flats,
            structures,
            parcels,
        }
    }

    /// Lets a structure, which must be the next one pushed.
    fn let_out(&mut self, kind: Kind, door: u16, tier: Tier) -> f32 {
        self.parcels.push(Parcel {
            building: (self.structures.len() / FLOATS_PER_BOX) as u32,
            door,
            tier,
            kind,
        });
        kind.mark()
    }

    /// Two parapets, and a pair of lamp standards a quarter of the way in from each bank.
    /// A bridge from the north bank to the south. `midstream` is how far along it from its middle
    /// the middle of the river lies, and `water` is half the river's width there.
    fn span_bridge(&mut self, from: Point, to: Point, half_width: f64, midstream: f64, water: f64) {
        let span = distance(from, to);
        let deck = Lot {
            centre: [f64::midpoint(from[0], to[0]), f64::midpoint(from[1], to[1])],
            along: [(to[0] - from[0]) / span, (to[1] - from[1]) / span],
            half_along: span / 2.0 - half_width - 0.5,
            half_across: half_width,
        };
        // The deck is a slab from wall to wall under the roadway, on piers with pointed noses
        // that stand a little proud of it upstream and down.
        push(
            &mut self.props,
            &deck.at(midstream, 0.0, water + 1.2, half_width + 1.1),
            1.1,
            -1.15,
            [0.3, PROP, CONCRETE, 0.0],
        );
        let piers = ((water * 2.0 / 26.0).round() as u32).max(1);
        for pier in 1..=piers {
            let along_m = midstream - water + water * 2.0 * f64::from(pier) / f64::from(piers + 1);
            push(
                &mut self.props,
                &deck.at(along_m, 0.0, 1.1, half_width + 0.4),
                RIVER_DROP_M - 0.9,
                -RIVER_DROP_M - 0.3,
                [0.3, PROP, CONCRETE, 0.0],
            );
            for nose in [1.0, 0.55] {
                push(
                    &mut self.props,
                    &deck.at(along_m, 0.0, 1.1 * nose, half_width + 0.4 + 2.4 * (1.6 - nose)),
                    RIVER_DROP_M - 1.6,
                    -RIVER_DROP_M - 0.3,
                    [0.3, PROP, CONCRETE, 0.0],
                );
            }
        }
        for side in [-1.0, 1.0] {
            let edge = side * (half_width + 0.45);
            push(
                &mut self.props,
                &deck.at(0.0, edge, deck.half_along, 0.4),
                1.25,
                0.0,
                [0.3, PROP, CONCRETE, 0.0],
            );
            // A steel arch over each side of the deck, in straight lengths, with a hanger down
            // to the deck where one length meets the next.
            let crown = (span * 0.2).min(16.0);
            let rise = |length: u32| {
                let along = f64::from(length) / f64::from(ARCH_LENGTHS) * 2.0 - 1.0;
                crown * (1.0 - along * along)
            };
            let length_m = deck.half_along * 2.0 / f64::from(ARCH_LENGTHS);
            for length in 0..ARCH_LENGTHS {
                let (near, far) = (rise(length), rise(length + 1));
                let middle = (f64::from(length) + 0.5) * length_m - deck.half_along;
                push(
                    &mut self.props,
                    &deck.at(middle, edge, length_m / 2.0, 0.35),
                    (far - near).abs() + 0.8,
                    near.min(far),
                    [0.3, PROP, TERRACOTTA, 0.0],
                );
                if length > 0 && length % 2 == 0 {
                    let hanger = deck.at(middle - length_m / 2.0, edge, 0.1, 0.1);
                    push(&mut self.props, &hanger, near, 0.0, [0.3, PROP, STEEL, 0.0]);
                }
            }
            for run in [-1.0, 1.0] {
                let post = deck.at(run * deck.half_along, edge, 0.32, 0.32);
                push(&mut self.props, &post, 7.5, 0.0, [0.3, PROP, STEEL, 0.0]);
                push(
                    &mut self.props,
                    &deck.at(run * deck.half_along, edge, 0.4, 0.4),
                    0.5,
                    7.5,
                    [0.3, PROP, LAMP, 0.0],
                );
            }
        }
    }

    /// Town: shops under flats and offices, rising to towers where downtown pulls hardest.
    fn build_block(&mut self, block: &Block, nodes: [u16; 4], district: u32, downtown: f64, tier: Tier, odds: u32) {
        let across = if block.dice(2) % 100 < 45 { 3 } else { 2 };
        let deep = if block.dice(3) % 100 < 30 { 3 } else { 2 };
        for i in 0..across {
            for j in 0..deep {
                let salt = 100 + (i * 3 + j) * 20;
                let lot = block.lot(
                    [f64::from(i) / f64::from(across), f64::from(i + 1) / f64::from(across)],
                    [f64::from(j) / f64::from(deep), f64::from(j + 1) / f64::from(deep)],
                );

                if block.dice(salt) % 100 < 5 {
                    self.plant_tree(
                        lot.centre,
                        lot.along,
                        2.6,
                        7.0 + block.roll(salt + 1) * 4.0,
                        block.roll(salt + 2),
                    );
                    continue;
                }

                let floors =
                    (2.0 + block.roll(salt + 1) * 3.0 + downtown * (5.0 + block.roll(salt + 2).powi(2) * 34.0)).round();
                let height = GROUND_FLOOR_M + floors * FLOOR_M + PARAPET_M;
                let palette = if block.dice(salt + 3) % 100 < 40 {
                    district
                } else {
                    block.dice(salt + 4) % 8
                } as f32;
                let seed = block.roll(salt + 5) as f32;

                let door = nearest(&block.corners, nodes, lot.centre);
                let shopfront = if block.dice(salt + 9).is_multiple_of(odds) {
                    self.let_out(Kind::Shopfront, door, tier)
                } else {
                    0.0
                };

                let mut roof = lot;
                if floors > 12.0 && block.dice(salt + 6) % 100 < 75 {
                    // A podium with a slimmer tower set back on top of it.
                    let podium = GROUND_FLOOR_M + (floors * 0.45).round() * FLOOR_M + PARAPET_M;
                    roof.half_along *= 0.66;
                    roof.half_across *= 0.66;
                    push(
                        &mut self.structures,
                        &lot,
                        podium,
                        0.0,
                        [seed, BUILDING, palette, shopfront],
                    );
                    let office = if block.dice(salt + 7).is_multiple_of(14) {
                        self.let_out(Kind::Office, door, tier)
                    } else {
                        0.0
                    };
                    push(
                        &mut self.structures,
                        &roof,
                        height - podium,
                        podium,
                        [seed, BUILDING, palette, office],
                    );
                } else {
                    push(
                        &mut self.structures,
                        &lot,
                        height,
                        0.0,
                        [seed, BUILDING, palette, shopfront],
                    );
                }
                self.clutter_roof(block, &roof, height, salt + 10);
                if floors > 20.0 && block.dice(salt + 11) % 100 < 22 {
                    let reach = roof.half_along.min(roof.half_across) * 0.6;
                    let pad = roof.at(0.0, 0.0, reach, reach);
                    push(&mut self.props, &pad, 0.7, height, [seed, PROP, HELIPAD, 0.0]);
                }
            }
        }
    }

    /// A lawn under trees. On the river it has a café to let.
    fn plant_park(&mut self, block: &Block, nodes: [u16; 4], tier: Tier, riverside: bool) {
        let lawn = block.lot([0.0, 1.0], [0.0, 1.0]);
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, LAWN, 0.0, 0.0]);

        if riverside {
            let pavilion = lawn.at(0.0, 0.0, 6.5, 4.2);
            let mark = self.let_out(Kind::Pavilion, nearest(&block.corners, nodes, lawn.centre), tier);
            push(
                &mut self.structures,
                &pavilion,
                GROUND_FLOOR_M + PARAPET_M,
                0.0,
                [block.roll(5) as f32, BUILDING, 0.0, mark],
            );
        }

        let playground = !riverside && tier == Tier::SideStreet;
        if playground {
            self.furnish_playground(&lawn.at(0.0, 0.0, 9.0, 3.0));
        }
        for tree in 0..16 {
            let salt = 20 + tree * 5;
            let spot = block.within(0.08 + block.roll(salt) * 0.84, 0.08 + block.roll(salt + 1) * 0.84);
            if (riverside || playground) && distance(spot, lawn.centre) < 11.0 {
                continue;
            }
            self.plant_tree(
                spot,
                lawn.along,
                2.2 + block.roll(salt + 2) * 1.8,
                7.0 + block.roll(salt + 3) * 6.0,
                block.roll(salt + 4),
            );
        }
    }

    /// Suburb: houses with pitched roofs in gardens, and now and then a shop on the corner.
    fn settle_block(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, LAWN, 1.0, 0.0]);

        let across = 3 + block.dice(2) % 2;
        let has_store = block.dice(3).is_multiple_of(STORE_ODDS);
        for i in 0..across {
            for j in 0..2 {
                let salt = 100 + (i * 2 + j) * 20;
                let lot = block.lot(
                    [f64::from(i) / f64::from(across), f64::from(i + 1) / f64::from(across)],
                    [f64::from(j) / 2.0, f64::from(j + 1) / 2.0],
                );
                let seed = block.roll(salt + 5) as f32;

                if has_store && (i, j) == (0, 0) {
                    let store = lot.at(0.0, 0.0, lot.half_along.min(8.0), lot.half_across.min(6.5));
                    let mark = self.let_out(Kind::CornerStore, nodes[0], tier);
                    push(
                        &mut self.structures,
                        &store,
                        GROUND_FLOOR_M + PARAPET_M,
                        0.0,
                        [seed, BUILDING, (block.dice(salt + 4) % 8) as f32, mark],
                    );
                    continue;
                }

                // Houses stand nearer their street, gable end on; gardens run back to the middle of the block.
                let street = lot.local(block.within((f64::from(i) + 0.5) / f64::from(across), f64::from(j)));
                let facing = if street[0].abs() > street[1].abs() {
                    [street[0].signum(), 0.0]
                } else {
                    [0.0, street[1].signum()]
                };
                let out = |metres: [f64; 2]| facing[0] * metres[0] + facing[1] * metres[1];
                if block.dice(salt + 6) % 100 < 60 {
                    let back = -(out([lot.half_along, lot.half_across]) - 2.2);
                    let run = (block.roll(salt + 7) - 0.5) * 2.0 * (out([lot.half_across, lot.half_along]) - 2.0);
                    self.plant_tree(
                        lot.at(
                            facing[0] * back + facing[1] * run,
                            facing[1] * back + facing[0] * run,
                            1.0,
                            1.0,
                        )
                        .centre,
                        lot.along,
                        1.7 + block.roll(salt + 8) * 1.1,
                        5.5 + block.roll(salt + 9) * 3.5,
                        block.roll(salt + 10),
                    );
                }
                if block.dice(salt) % 100 < 7 {
                    continue;
                }

                let half = [
                    (lot.half_along * (0.6 + block.roll(salt + 1) * 0.2)).min(8.0),
                    (lot.half_across * 0.62).min(5.4),
                ];
                let forward = (out([lot.half_along, lot.half_across]) - out(half) - 1.4).max(0.0);
                let house = lot.at(facing[0] * forward, facing[1] * forward, half[0], half[1]);
                let storeys = if block.dice(salt + 2) % 100 < 45 { 2.0 } else { 1.0 };
                let eaves = 0.5 + storeys * 2.9;
                let roofing = [SLATE, TERRACOTTA, BARK, FELT][(block.dice(salt + 3) % 4) as usize];
                push(
                    &mut self.structures,
                    &house,
                    eaves,
                    0.0,
                    [seed, HOUSE, (block.dice(salt + 4) % 8) as f32, 0.0],
                );
                push(
                    &mut self.structures,
                    &house.at(0.0, 0.0, house.half_along + 0.45, house.half_across + 0.45),
                    house.half_across * (0.55 + block.roll(salt + 11) * 0.3),
                    eaves,
                    [seed, ROOF, roofing, 0.0],
                );
                if block.dice(salt + 12) % 100 < 35 {
                    let side = if block.dice(salt + 13) & 1 == 0 { -1.0 } else { 1.0 };
                    push(
                        &mut self.props,
                        &house.at(side * house.half_along * 0.5, 0.0, 0.45, 0.45),
                        eaves + house.half_across * 0.5 + 1.3,
                        0.0,
                        [seed, PROP, BRICK, 0.0],
                    );
                }
            }
        }
    }

    /// A handful more trees, scattered over the whole block.
    fn plant_copse(&mut self, block: &Block, salt: u32, trees: u32) {
        for tree in 0..trees {
            let salt = salt + tree * 4;
            self.plant_tree(
                block.within(0.04 + block.roll(salt) * 0.92, 0.04 + block.roll(salt + 1) * 0.92),
                [1.0, 0.0],
                2.0 + block.roll(salt + 2) * 1.6,
                6.5 + block.roll(salt + 3) * 6.0,
                block.roll(salt + 2),
            );
        }
    }

    /// A shopping centre: a hall of shops and an anchor store in the middle of their car park.
    fn build_mall(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, YARD, 0.0, 0.0]);
        let door = nodes[(block.dice(5) % 4) as usize];
        let paint = (block.dice(6) % 8) as f32;

        let units = 4 + block.dice(7) % 3;
        for unit in 0..units {
            let salt = 100 + unit * 8;
            let run = |at: u32| 0.12 + 0.5 * f64::from(at) / f64::from(units);
            let lot = block.lot([run(unit), run(unit + 1)], [0.34, 0.7]);
            let shop = lot.at(0.0, 0.0, lot.half_along + GAP_M * 0.9, lot.half_across + GAP_M * 0.9);
            let mark = if block.dice(salt).is_multiple_of(3) {
                self.let_out(Kind::MallUnit, door, tier)
            } else {
                0.0
            };
            push(
                &mut self.structures,
                &shop,
                GROUND_FLOOR_M + FLOOR_M + PARAPET_M,
                0.0,
                [block.roll(salt + 1) as f32, BUILDING, paint, mark],
            );
        }

        let anchor = block.lot([0.64, 0.9], [0.22, 0.82]);
        let mark = if block.dice(8) & 1 == 0 {
            self.let_out(Kind::Anchor, door, tier)
        } else {
            0.0
        };
        let height = GROUND_FLOOR_M + 2.0 * FLOOR_M + PARAPET_M;
        push(
            &mut self.structures,
            &anchor,
            height,
            0.0,
            [block.roll(9) as f32, BUILDING, (block.dice(10) % 8) as f32, mark],
        );
        self.clutter_roof(block, &anchor, height, 40);

        // A sign on a mast at the corner, and trees along the rows of cars.
        let mast = block.lot([0.0, 0.08], [0.0, 0.08]);
        push(
            &mut self.props,
            &mast.at(0.0, 0.0, 0.3, 0.3),
            11.0,
            0.0,
            [0.3, PROP, STEEL, 0.0],
        );
        push(
            &mut self.props,
            &mast.at(0.0, 0.0, 2.4, 0.4),
            2.6,
            11.0,
            [0.3, PROP, TANK, 0.0],
        );
        push(
            &mut self.props,
            &mast.at(0.0, 0.0, 2.2, 0.12),
            0.18,
            13.6,
            [0.3, PROP, LAMP, 0.0],
        );
        for tree in 0..8 {
            let spot = block.within(
                0.1 + 0.8 * f64::from(tree / 2) / 3.0,
                if tree % 2 == 0 { 0.1 } else { 0.92 },
            );
            self.plant_tree(spot, [1.0, 0.0], 1.6, 5.5, block.roll(60 + tree));
        }
        self.fill_bays(block, 0.1, 0.96, &[0.1, 0.1 + 0.8 / 3.0, 0.1 + 1.6 / 3.0, 0.9], 800);
    }

    /// A parade of shops along the back of a car park, on a busy road among the houses.
    fn build_parade(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, YARD, 0.0, 0.0]);
        let paint = (block.dice(6) % 8) as f32;
        for unit in 0..5_u32 {
            let salt = 100 + unit * 8;
            let lot = block.lot([f64::from(unit) / 5.0, f64::from(unit + 1) / 5.0], [0.62, 0.97]);
            let shop = lot.at(0.0, 0.0, lot.half_along + GAP_M * 0.9, lot.half_across + GAP_M * 0.9);
            let mark = if unit == 2 && block.dice(salt) & 1 == 0 {
                self.let_out(Kind::MallUnit, nodes[2], tier)
            } else {
                0.0
            };
            push(
                &mut self.structures,
                &shop,
                GROUND_FLOOR_M + PARAPET_M,
                0.0,
                [block.roll(salt + 1) as f32, BUILDING, paint, mark],
            );
        }

        // A drive-through on the corner by the road.
        let hut = block.lot([0.06, 0.3], [0.06, 0.3]);
        let mark = if block.dice(8).is_multiple_of(4) {
            self.let_out(Kind::CornerStore, nodes[0], tier)
        } else {
            0.0
        };
        push(
            &mut self.structures,
            &hut.at(0.0, 0.0, hut.half_along.min(7.0), hut.half_across.min(5.0)),
            GROUND_FLOOR_M + PARAPET_M,
            0.0,
            [block.roll(9) as f32, BUILDING, (block.dice(10) % 8) as f32, mark],
        );
        for tree in 0..4 {
            let spot = block.within(0.45 + 0.16 * f64::from(tree), 0.06);
            self.plant_tree(spot, [1.0, 0.0], 1.6, 5.5, block.roll(60 + tree));
        }
        self.fill_bays(block, 0.36, 0.96, &[0.45, 0.61, 0.77, 0.93], 800);
    }

    /// Terraces: joined houses in two rows, back to back across their gardens, with now and
    /// then a shop at the end of a row.
    fn build_terraces(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, LAWN, 1.0, 0.0]);
        let houses = 6 + block.dice(2) % 3;
        let roofing = [SLATE, TERRACOTTA, FELT][(block.dice(3) % 3) as usize];
        let storeys = 2.0 + f64::from(block.dice(5) % 2);
        let eaves = 0.5 + storeys * 2.9;

        for row in 0..2_u32 {
            let depth = if row == 0 { [0.0, 0.34] } else { [0.66, 1.0] };
            for house in 0..houses {
                let salt = 100 + (row * 10 + house) * 6;
                let lot = block.lot(
                    [
                        f64::from(house) / f64::from(houses),
                        f64::from(house + 1) / f64::from(houses),
                    ],
                    depth,
                );
                let joined = lot.at(0.0, 0.0, lot.half_along + GAP_M * 0.9, lot.half_across + GAP_M * 0.9);
                let seed = block.roll(salt) as f32;
                if house == 0 && block.dice(salt + 1).is_multiple_of(12) {
                    let mark = self.let_out(Kind::CornerStore, nodes[(row * 2) as usize], tier);
                    push(
                        &mut self.structures,
                        &joined,
                        eaves + PARAPET_M,
                        0.0,
                        [seed, BUILDING, (block.dice(salt + 2) % 8) as f32, mark],
                    );
                    continue;
                }
                push(
                    &mut self.structures,
                    &joined,
                    eaves,
                    0.0,
                    [seed, HOUSE, (block.dice(salt + 2) % 8) as f32, 0.0],
                );
                push(
                    &mut self.structures,
                    &joined.at(0.0, 0.0, joined.half_along + 0.3, joined.half_across + 0.3),
                    joined.half_across.min(joined.half_along) * 0.7,
                    eaves,
                    [seed, ROOF, roofing, 0.0],
                );
            }
        }
        for tree in 0..5 {
            let spot = block.within(0.1 + 0.2 * f64::from(tree), 0.44 + block.roll(40 + tree) * 0.12);
            self.plant_tree(
                spot,
                [1.0, 0.0],
                1.8,
                5.5 + block.roll(50 + tree) * 3.0,
                block.roll(60 + tree),
            );
        }
    }

    /// A school: a long brick building, a hall, buses at the kerb, a playground, and a playing
    /// field with a running track round it.
    fn build_school(&mut self, block: &Block) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, LAWN, 0.0, 0.0]);
        let field = [
            block.within(0.46, 0.1),
            block.within(0.96, 0.1),
            block.within(0.46, 0.9),
            block.within(0.96, 0.9),
        ];
        pave(&mut self.flats, field, [0.5, PITCH, 1.0, 0.0]);
        let yard = [
            block.within(0.03, 0.6),
            block.within(0.42, 0.6),
            block.within(0.03, 0.98),
            block.within(0.42, 0.98),
        ];
        pave(&mut self.flats, yard, [0.5, YARD, 0.0, 0.0]);

        let classrooms = block.lot([0.04, 0.4], [0.06, 0.56]);
        let height = GROUND_FLOOR_M + 2.0 * FLOOR_M + PARAPET_M;
        push(
            &mut self.structures,
            &classrooms,
            height,
            0.0,
            [block.roll(5) as f32, BUILDING, BRICK, 0.0],
        );
        self.clutter_roof(block, &classrooms, height, 40);
        // A clock tower over the front door, and the flag beside it.
        let tower = classrooms.at(0.0, classrooms.half_across - 2.4, 2.4, 2.4);
        push(&mut self.structures, &tower, 5.0, height, [0.2, BUILDING, BRICK, 0.0]);
        push(
            &mut self.structures,
            &tower.at(0.0, 0.0, 2.8, 2.8),
            3.4,
            height + 5.0,
            [0.4, ROOF, SLATE, 0.0],
        );
        let pole = classrooms.at(classrooms.half_along - 1.0, classrooms.half_across + 3.0, 0.1, 0.1);
        push(&mut self.props, &pole, 10.0, 0.0, [0.3, PROP, STEEL, 0.0]);
        push(
            &mut self.props,
            &pole.at(0.9, 0.0, 0.9, 0.05),
            1.1,
            8.8,
            [0.3, PROP, SEATS, 0.0],
        );

        let hall = block.lot([0.24, 0.41], [0.64, 0.96]);
        push(
            &mut self.structures,
            &hall,
            7.0,
            0.0,
            [block.roll(6) as f32, SHED, BRICK, 0.0],
        );
        push(
            &mut self.structures,
            &hall.at(0.0, 0.0, hall.half_along + 0.3, hall.half_across + 0.3),
            2.6,
            7.0,
            [0.4, ROOF, SLATE, 0.0],
        );

        let kerb = block.lot([0.04, 0.22], [0.62, 0.96]);
        for bus in 0..3 {
            let parked = kerb.at(0.0, (f64::from(bus) - 1.0) * 4.2, kerb.half_along.min(5.4), 1.25);
            push(&mut self.props, &parked, 1.3, 0.0, [0.3, BODY, BUS_YELLOW, 1.0]);
            push(
                &mut self.props,
                &parked.at(0.0, 0.0, parked.half_along - 0.1, 1.17),
                1.6,
                1.3,
                [0.3, CABIN, BUS_YELLOW, 1.0],
            );
        }
        self.furnish_playground(&block.lot([0.44, 0.6], [0.02, 0.1]));
        for tree in 0..6 {
            let spot = block.within(0.06 + 0.07 * f64::from(tree), 0.03);
            self.plant_tree(spot, [1.0, 0.0], 1.8, 6.5, block.roll(60 + tree));
        }
    }

    /// Swings, a slide and a climbing frame, in bright paint.
    fn furnish_playground(&mut self, lot: &Lot) {
        for (toy, paint) in [3.0, SEATS, 4.0].into_iter().enumerate() {
            let along_m = (toy as f64 - 1.0) * lot.half_along * 0.6;
            let frame = lot.at(along_m, 0.0, 1.6, 0.12);
            push(&mut self.props, &frame, 0.14, 2.3, [0.3, PROP, paint, 0.0]);
            for leg in [-1.0, 1.0] {
                push(
                    &mut self.props,
                    &frame.at(leg * 1.5, 0.0, 0.1, 0.5),
                    2.3,
                    0.0,
                    [0.3, PROP, paint, 0.0],
                );
            }
            push(
                &mut self.props,
                &frame.at(0.0, 0.9, 0.5, 0.9),
                0.9,
                0.0,
                [0.3, PROP, paint, 0.0],
            );
        }
    }

    /// The county fair, on four blocks: the rodeo arena, the midway, the stock barns and the
    /// field where everyone parks.
    fn hold_fair(&mut self, block: &Block, nodes: [u16; 4], tier: Tier, quarter: u32) {
        if quarter == 3 {
            pave(&mut self.flats, block.ground(), [block.roll(4) as f32, YARD, 0.0, 0.0]);
            // The gate: two posts and a banner between them.
            let gate = block.lot([0.4, 0.6], [0.0, 0.06]);
            for post in [-1.0, 1.0] {
                push(
                    &mut self.props,
                    &gate.at(post * 6.0, 0.0, 0.4, 0.4),
                    7.5,
                    0.0,
                    [0.3, PROP, SEATS, 0.0],
                );
            }
            push(
                &mut self.props,
                &gate.at(0.0, 0.0, 6.4, 0.25),
                1.6,
                5.9,
                [0.3, PROP, 3.0, 0.0],
            );
            for tree in 0..10 {
                let spot = block.within(
                    0.06 + 0.88 * f64::from(tree % 5) / 4.0,
                    if tree < 5 { 0.5 } else { 0.95 },
                );
                self.plant_tree(spot, [1.0, 0.0], 1.8, 6.0, block.roll(60 + tree));
            }
            return;
        }
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, ARENA, 1.0, 0.0]);

        match quarter {
            0 => self.build_rodeo(block, nodes, tier),
            1 => self.pitch_midway(block, nodes, tier),
            _ => {
                // Stock barns in a row, and a show ring in front of them.
                for barn in 0..3 {
                    let run = 0.06 + 0.31 * f64::from(barn);
                    let lot = block.lot([run, run + 0.26], [0.08, 0.58]);
                    push(
                        &mut self.structures,
                        &lot,
                        5.5,
                        0.0,
                        [block.roll(20 + barn) as f32, SHED, RUST, 0.0],
                    );
                    push(
                        &mut self.structures,
                        &lot.at(0.0, 0.0, lot.half_along + 0.3, lot.half_across + 0.3),
                        3.0,
                        5.5,
                        [0.4, ROOF, TIN, 0.0],
                    );
                }
                let ring = [
                    block.within(0.3, 0.68),
                    block.within(0.7, 0.68),
                    block.within(0.3, 0.94),
                    block.within(0.7, 0.94),
                ];
                pave(&mut self.flats, ring, [0.5, ARENA, 0.0, 0.0]);
            }
        }
    }

    /// The rodeo arena: raked dirt inside a rail, bucking chutes at one end, bleachers down both
    /// sides, an announcer's box and floodlights.
    fn build_rodeo(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        let arena = [
            block.within(0.16, 0.3),
            block.within(0.84, 0.3),
            block.within(0.16, 0.7),
            block.within(0.84, 0.7),
        ];
        pave(&mut self.flats, arena, [0.5, ARENA, 0.0, 0.0]);

        for (side, near) in [(-1.0, 0.3), (1.0, 0.7)] {
            for step in 0..5 {
                let (inner, outer) = (
                    near + side * (0.02 + 0.035 * f64::from(step)),
                    near + side * (0.02 + 0.035 * f64::from(step + 1)),
                );
                let row = block.lot([0.2, 0.8], [inner.min(outer), inner.max(outer)]);
                let bench = row.at(0.0, 0.0, row.half_along + GAP_M, row.half_across + GAP_M);
                let paint = if step % 2 == 0 { SEATS } else { STEEL };
                push(
                    &mut self.props,
                    &bench,
                    1.1 * f64::from(step + 1),
                    0.0,
                    [0.3, PROP, paint, 0.0],
                );
            }
            // A tin roof over the back rows.
            let back = block.lot(
                [0.2, 0.8],
                [
                    (near + side * 0.12).min(near + side * 0.21),
                    (near + side * 0.12).max(near + side * 0.21),
                ],
            );
            push(
                &mut self.props,
                &back.at(0.0, 0.0, back.half_along + 3.0, back.half_across + 3.0),
                0.4,
                9.0,
                [0.3, PROP, TIN, 0.0],
            );
            for post in [-1.0, 0.0, 1.0] {
                let leg = back.at(post * back.half_along, side * back.half_across, 0.2, 0.2);
                push(&mut self.props, &leg, 9.0, 0.0, [0.3, PROP, STEEL, 0.0]);
            }
        }

        // Chutes at the west end, with the announcer's box over them.
        let chutes = block.lot([0.08, 0.15], [0.34, 0.66]);
        for chute in 0..6 {
            let across_m = (f64::from(chute) - 2.5) * chutes.half_across / 3.0;
            push(
                &mut self.props,
                &chutes.at(0.0, across_m, chutes.half_along + 2.0, 0.12),
                1.9,
                0.0,
                [0.3, PROP, STEEL, 0.0],
            );
        }
        let booth = chutes.at(0.0, 0.0, 2.6, 4.5);
        let mark = self.let_out(Kind::Concession, nearest(&block.corners, nodes, booth.centre), tier);
        push(&mut self.structures, &booth, 3.2, 4.2, [0.7, BUILDING, 3.0, mark]);
        for leg in [-1.0, 1.0] {
            push(
                &mut self.props,
                &booth.at(0.0, leg * 4.0, 0.25, 0.25),
                4.2,
                0.0,
                [0.3, PROP, STEEL, 0.0],
            );
        }

        for (s, t) in [(0.14, 0.24), (0.86, 0.24), (0.14, 0.76), (0.86, 0.76)] {
            let mast = Lot {
                centre: block.within(s, t),
                along: [1.0, 0.0],
                half_along: 0.3,
                half_across: 0.3,
            };
            push(&mut self.props, &mast, 20.0, 0.0, [0.3, PROP, STEEL, 0.0]);
            push(
                &mut self.props,
                &mast.at(0.0, 0.0, 1.6, 0.4),
                1.2,
                20.0,
                [0.3, PROP, LAMP, 0.0],
            );
        }
    }

    /// The midway: a big wheel, a big top, a carousel, and two rows of stalls to let, under
    /// strings of lights.
    fn pitch_midway(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        let ground = block.lot([0.0, 1.0], [0.0, 1.0]);

        // The wheel stands in the plane of the block's long axis: a rim, a hub, and gondolas.
        let wheel = ground.at(-ground.half_along * 0.48, -ground.half_across * 0.42, 0.5, 0.5);
        let (radius, hub) = (15.0_f64, 17.5_f64);
        for part in 0..36_u32 {
            let turn = f64::from(part) / 36.0 * std::f64::consts::TAU;
            let rim = wheel.at(turn.sin() * radius, 0.0, 0.75, 0.3);
            push(
                &mut self.props,
                &rim,
                0.6,
                hub + turn.cos() * radius - 0.3,
                [0.3, PROP, STEEL, 0.0],
            );
            if part % 3 == 0 {
                let paint = [3.0, SEATS, 4.0, 5.0][(part / 3 % 4) as usize];
                let gondola = wheel.at(turn.sin() * radius, 0.0, 1.0, 0.9);
                push(
                    &mut self.props,
                    &gondola,
                    1.5,
                    hub + turn.cos() * radius - 2.1,
                    [0.3, PROP, paint, 0.0],
                );
                // A spoke, in three short lengths.
                for length in 1..4 {
                    let out = radius * f64::from(length) / 4.0;
                    let spoke = wheel.at(turn.sin() * out, 0.0, 0.3, 0.12);
                    push(
                        &mut self.props,
                        &spoke,
                        0.6,
                        hub + turn.cos() * out - 0.3,
                        [0.3, PROP, STEEL, 0.0],
                    );
                }
            }
        }
        for side in [-1.0, 1.0] {
            for step in 0..6 {
                let lean = 5.0 * (1.0 - f64::from(step) / 6.0);
                for foot in [-1.0, 1.0] {
                    let leg = wheel.at(foot * lean, side * 1.3, 0.35, 0.25);
                    push(
                        &mut self.props,
                        &leg,
                        hub / 6.0,
                        hub / 6.0 * f64::from(step),
                        [0.3, PROP, STEEL, 0.0],
                    );
                }
            }
        }
        push(
            &mut self.props,
            &wheel.at(0.0, 0.0, 0.7, 1.5),
            1.4,
            hub - 0.7,
            [0.3, PROP, LAMP, 0.0],
        );

        // The big top: striped canvas walls under a peaked roof.
        let tent = ground.at(ground.half_along * 0.42, -ground.half_across * 0.45, 11.0, 8.0);
        push(&mut self.props, &tent, 4.0, 0.0, [0.3, PROP, SEATS, 0.0]);
        push(
            &mut self.structures,
            &tent.at(0.0, 0.0, 11.6, 8.6),
            7.0,
            4.0,
            [0.4, ROOF, 0.0, 0.0],
        );
        push(
            &mut self.props,
            &tent.at(0.0, 0.0, 0.12, 0.12),
            3.0,
            10.5,
            [0.3, PROP, STEEL, 0.0],
        );
        push(
            &mut self.props,
            &tent.at(0.8, 0.0, 0.8, 0.05),
            0.9,
            12.4,
            [0.3, PROP, 3.0, 0.0],
        );

        // The carousel.
        let carousel = ground.at(0.0, ground.half_across * 0.08, 4.5, 4.5);
        push(&mut self.props, &carousel, 0.5, 0.0, [0.3, PROP, 3.0, 0.0]);
        push(
            &mut self.props,
            &carousel.at(0.0, 0.0, 0.5, 0.5),
            3.4,
            0.5,
            [0.3, PROP, SEATS, 0.0],
        );
        push(
            &mut self.structures,
            &carousel.at(0.0, 0.0, 5.0, 5.0),
            2.4,
            3.6,
            [0.4, ROOF, 17.0, 0.0],
        );
        for horse in 0..8_u32 {
            let turn = f64::from(horse) / 8.0 * std::f64::consts::TAU;
            let mount = carousel.at(turn.cos() * 3.3, turn.sin() * 3.3, 0.5, 0.25);
            push(
                &mut self.props,
                &mount,
                1.1,
                1.0,
                [0.3, PROP, [0.0, 4.0, 5.0, 1.0][(horse % 4) as usize], 0.0],
            );
        }

        // Stalls down both sides of the midway, every other one to let.
        for (row, across) in [0.5, 0.86].into_iter().enumerate() {
            for stall in 0..7_u32 {
                let along_m = (f64::from(stall) - 3.0) * ground.half_along * 0.26;
                let booth = ground.at(along_m, (across - 0.5) * 2.0 * ground.half_across, 3.4, 2.4);
                let mark = if (stall + row as u32).is_multiple_of(2) {
                    self.let_out(Kind::Concession, nearest(&block.corners, nodes, booth.centre), tier)
                } else {
                    0.0
                };
                let seed = block.roll(200 + stall * 2 + row as u32) as f32;
                push(
                    &mut self.structures,
                    &booth,
                    GROUND_FLOOR_M + PARAPET_M,
                    0.0,
                    [seed, BUILDING, (stall % 8) as f32, mark],
                );
            }
        }
        // Strings of lights over the midway, from pole to pole.
        for pole in 0..9_u32 {
            let along_m = (f64::from(pole) - 4.0) * ground.half_along * 0.22;
            let post = ground.at(along_m, 0.36 * ground.half_across, 0.1, 0.1);
            push(&mut self.props, &post, 5.0, 0.0, [0.3, PROP, STEEL, 0.0]);
            push(
                &mut self.props,
                &post.at(0.0, 0.0, 0.18, 0.18),
                0.25,
                5.0,
                [0.3, PROP, LAMP, 0.0],
            );
        }
    }

    /// The common: a big park on four blocks, with a wood and a bandstand, playing fields, a
    /// café and playground, and a formal garden round a fountain.
    fn lay_common(&mut self, block: &Block, nodes: [u16; 4], tier: Tier, quarter: u32) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, LAWN, 0.0, 0.0]);
        let lawn = block.lot([0.0, 1.0], [0.0, 1.0]);
        match quarter {
            0 => {
                let stand = lawn.at(0.0, 0.0, 4.0, 4.0);
                push(&mut self.props, &stand, 0.9, 0.0, [0.3, PROP, CONCRETE, 0.0]);
                for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    push(
                        &mut self.props,
                        &stand.at(x * 3.5, z * 3.5, 0.15, 0.15),
                        3.2,
                        0.9,
                        [0.3, PROP, 0.0, 0.0],
                    );
                }
                push(
                    &mut self.structures,
                    &stand.at(0.0, 0.0, 4.6, 4.6),
                    2.2,
                    4.1,
                    [0.4, ROOF, SAGE, 0.0],
                );
                for tree in 0..46 {
                    let salt = 300 + tree * 4;
                    let spot = block.within(0.05 + block.roll(salt) * 0.9, 0.05 + block.roll(salt + 1) * 0.9);
                    if distance(spot, lawn.centre) > 9.0 {
                        self.plant_tree(
                            spot,
                            [1.0, 0.0],
                            2.2 + block.roll(salt + 2) * 1.8,
                            7.0 + block.roll(salt + 3) * 7.0,
                            block.roll(salt + 2),
                        );
                    }
                }
            }
            1 => {
                for (first, last) in [(0.08, 0.46), (0.54, 0.92)] {
                    let pitch = [
                        block.within(0.1, first),
                        block.within(0.9, first),
                        block.within(0.1, last),
                        block.within(0.9, last),
                    ];
                    pave(&mut self.flats, pitch, [0.5, PITCH, 0.0, 0.0]);
                }
                for tree in 0..8 {
                    let spot = block.within(0.04 + 0.92 * f64::from(tree % 2), 0.1 + 0.26 * f64::from(tree / 2));
                    self.plant_tree(spot, [1.0, 0.0], 2.0, 7.0, block.roll(60 + tree));
                }
            }
            2 => {
                let cafe = lawn.at(-lawn.half_along * 0.4, 0.0, 7.0, 4.5);
                let mark = self.let_out(Kind::Pavilion, nearest(&block.corners, nodes, cafe.centre), tier);
                push(
                    &mut self.structures,
                    &cafe,
                    GROUND_FLOOR_M + PARAPET_M,
                    0.0,
                    [block.roll(5) as f32, BUILDING, 0.0, mark],
                );
                self.furnish_playground(&lawn.at(lawn.half_along * 0.4, 0.0, 12.0, 4.0));
                self.plant_copse(block, 300, 14);
            }
            _ => {
                let square = [
                    block.within(0.3, 0.3),
                    block.within(0.7, 0.3),
                    block.within(0.3, 0.7),
                    block.within(0.7, 0.7),
                ];
                pave(&mut self.flats, square, [0.5, PLAZA, 0.0, 0.0]);
                let fountain = lawn.at(0.0, 0.0, 3.6, 3.6);
                push(&mut self.props, &fountain, 0.7, 0.0, [0.3, PROP, CONCRETE, 0.0]);
                push(
                    &mut self.props,
                    &fountain.at(0.0, 0.0, 3.0, 3.0),
                    0.1,
                    0.7,
                    [0.3, PROP, 4.0, 0.0],
                );
                push(
                    &mut self.props,
                    &fountain.at(0.0, 0.0, 0.5, 0.5),
                    2.4,
                    0.7,
                    [0.3, PROP, CONCRETE, 0.0],
                );
                // Avenues of trees along the four walks to the fountain.
                for tree in 0..24 {
                    let (walk, place) = (tree / 6, f64::from(tree % 6));
                    let (s, t) = match walk {
                        0 => (0.04 + 0.04 * place, 0.44 + 0.12 * (place % 2.0)),
                        1 => (0.96 - 0.04 * place, 0.44 + 0.12 * (place % 2.0)),
                        2 => (0.44 + 0.12 * (place % 2.0), 0.04 + 0.04 * place),
                        _ => (0.44 + 0.12 * (place % 2.0), 0.96 - 0.04 * place),
                    };
                    self.plant_tree(block.within(s, t), [1.0, 0.0], 1.8, 6.5, block.roll(60 + tree));
                }
            }
        }
    }

    /// Farmland the city has not reached yet, with a barn in one field in three.
    fn sow_fields(&mut self, block: &Block) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, LAWN, 2.0, 0.0]);
        if block.dice(5).is_multiple_of(3) {
            let barn = block.lot([0.1, 0.34], [0.1, 0.3]);
            push(
                &mut self.structures,
                &barn,
                6.0,
                0.0,
                [block.roll(6) as f32, SHED, RUST, 0.0],
            );
            push(
                &mut self.structures,
                &barn.at(0.0, 0.0, barn.half_along + 0.3, barn.half_across + 0.3),
                3.2,
                6.0,
                [0.4, ROOF, TIN, 0.0],
            );
        }
        self.plant_copse(block, 300, 3);
    }

    /// City hall on its square: a stone block with two wings and a clock tower.
    fn build_civic(&mut self, block: &Block) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, PLAZA, 0.0, 0.0]);
        let hall = block.lot([0.2, 0.8], [0.42, 0.86]);
        push(&mut self.structures, &hall, 24.0, 0.0, [0.21, BUILDING, CONCRETE, 0.0]);
        for side in [-1.0, 1.0] {
            let wing = hall.at(side * (hall.half_along - 5.0), -hall.half_across - 5.0, 5.0, 6.0);
            push(&mut self.structures, &wing, 17.0, 0.0, [0.21, BUILDING, CONCRETE, 0.0]);
        }
        let tower = hall.at(0.0, 0.0, 5.5, 5.5);
        push(
            &mut self.structures,
            &tower,
            30.0,
            24.0,
            [0.21, BUILDING, CONCRETE, 0.0],
        );
        push(
            &mut self.structures,
            &tower.at(0.0, 0.0, 6.2, 6.2),
            11.0,
            54.0,
            [0.4, ROOF, SLATE, 0.0],
        );
        for tree in 0..10 {
            let spot = block.within(
                0.08 + 0.84 * f64::from(tree % 5) / 4.0,
                if tree < 5 { 0.08 } else { 0.24 },
            );
            self.plant_tree(spot, [1.0, 0.0], 2.0, 7.0, block.roll(60 + tree));
        }
    }

    /// One side of the university: brick ranges round three sides of a lawn.
    fn build_campus(&mut self, block: &Block) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, LAWN, 0.0, 0.0]);
        for (range, (s, t)) in [
            ([0.04, 0.96], [0.03, 0.24]),
            ([0.03, 0.25], [0.34, 0.97]),
            ([0.75, 0.97], [0.34, 0.97]),
        ]
        .into_iter()
        .enumerate()
        {
            let salt = 100 + range as u32 * 8;
            let lot = block.lot(s, t);
            let height = GROUND_FLOOR_M + (2.0 + f64::from(block.dice(salt) % 3)) * FLOOR_M;
            push(
                &mut self.structures,
                &lot,
                height,
                0.0,
                [block.roll(salt + 1) as f32, BUILDING, BRICK, 0.0],
            );
            push(
                &mut self.structures,
                &lot.at(0.0, 0.0, lot.half_along + 0.4, lot.half_across + 0.4),
                lot.half_across * 0.6,
                height,
                [0.4, ROOF, SLATE, 0.0],
            );
        }
        for tree in 0..7 {
            let spot = block.within(0.34 + block.roll(40 + tree) * 0.32, 0.36 + block.roll(50 + tree) * 0.55);
            self.plant_tree(
                spot,
                [1.0, 0.0],
                2.4,
                8.0 + block.roll(60 + tree) * 4.0,
                block.roll(70 + tree),
            );
        }
    }

    /// The hospital: a tall ward block between two wings, with a helipad on its roof.
    fn build_hospital(&mut self, block: &Block) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, PLAZA, 0.0, 0.0]);
        let wards = block.lot([0.1, 0.9], [0.36, 0.64]);
        push(&mut self.structures, &wards, 38.0, 0.0, [0.63, BUILDING, 6.0, 0.0]);
        for run in [[0.08, 0.3], [0.7, 0.92]] {
            let wing = block.lot(run, [0.06, 0.94]);
            push(&mut self.structures, &wing, 21.0, 0.0, [0.63, BUILDING, 6.0, 0.0]);
            self.clutter_roof(block, &wing, 21.0, 40);
        }
        push(
            &mut self.props,
            &wards.at(0.0, 0.0, 7.0, 7.0),
            0.7,
            38.0,
            [0.3, PROP, CONCRETE, 0.0],
        );
        for corner in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
            let lamp = wards.at(corner[0] * 6.4, corner[1] * 6.4, 0.12, 0.12);
            push(&mut self.props, &lamp, 0.2, 38.7, [0.3, PROP, LAMP, 0.0]);
        }
    }

    /// The works: sheds on hardstanding, tank farms, the odd chimney.
    fn build_works(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        let yard = (self.flats.len() / FLOATS_PER_BOX) as u32;
        let layout = block.dice(2) % 3;
        let to_let = layout == 2 && block.dice(3).is_multiple_of(3);
        if to_let {
            self.grounds.push(Parcel {
                building: yard,
                door: nodes[3],
                tier,
                kind: Kind::Yard,
            });
        }
        let mark = if to_let { Kind::Yard.mark() } else { 0.0 };
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, YARD, 0.0, mark]);

        let sheds: &[[f64; 2]] = match layout {
            0 => &[[0.02, 0.98]],
            1 => &[[0.0, 0.47], [0.53, 1.0]],
            _ => &[[0.0, 0.52]],
        };
        for (shed, span) in sheds.iter().zip(0_u32..) {
            let salt = 100 + span * 20;
            let lot = block.lot(*shed, [0.04, 0.96]);
            let height = 7.0 + block.roll(salt) * 6.0;
            let cladding = [TIN, RUST, SAGE, CONCRETE, BRICK][(block.dice(salt + 1) % 5) as usize];
            let seed = block.roll(salt + 2) as f32;

            let mark = if block.dice(salt + 3).is_multiple_of(6) {
                self.let_out(Kind::Warehouse, nearest(&block.corners, nodes, lot.centre), tier)
            } else {
                0.0
            };
            push(&mut self.structures, &lot, height, 0.0, [seed, SHED, cladding, mark]);
            push(
                &mut self.structures,
                &lot.at(0.0, 0.0, lot.half_along + 0.3, lot.half_across + 0.3),
                1.6 + block.roll(salt + 4) * 1.6,
                height,
                [seed, ROOF, if cladding == BRICK { SLATE } else { TIN }, 0.0],
            );

            if block.dice(salt + 5) % 100 < 30 {
                let side = if block.dice(salt + 6) & 1 == 0 { -1.0 } else { 1.0 };
                let stack = lot.at(side * (lot.half_along - 2.5), lot.half_across - 2.5, 1.2, 1.2);
                push(
                    &mut self.props,
                    &stack,
                    height + 12.0 + block.roll(salt + 7) * 14.0,
                    0.0,
                    [seed, PROP, BRICK, 0.0],
                );
            }
        }

        if layout == 2 {
            let farm = block.lot([0.6, 1.0], [0.04, 0.96]);
            let tanks = 2 + block.dice(60) % 3;
            for tank in 0..tanks {
                let salt = 61 + tank * 4;
                let girth = (farm.half_along * 0.62).min(4.6) * (0.75 + block.roll(salt) * 0.25);
                let run = (f64::from(tank) + 0.5) / f64::from(tanks) * 2.0 - 1.0;
                let paint = [TANK, STEEL, TERRACOTTA][(block.dice(salt + 1) % 3) as usize];
                push(
                    &mut self.props,
                    &farm.at(0.0, run * (farm.half_across - girth), girth, girth),
                    5.0 + block.roll(salt + 2) * 7.0,
                    0.0,
                    [block.roll(salt + 3) as f32, PROP, paint, 0.0],
                );
            }
        }
    }

    /// A bowl of stands around a pitch, open at the gate, with floodlights and kiosks to let.
    fn raise_stadium(&mut self, block: &Block, gate: u16, downtown: f64) {
        const SEGMENTS: u32 = 36;
        const TIERS: u32 = 3;
        const TOP_M: f64 = 15.0;

        let ground = block.lot([0.0, 1.0], [0.0, 1.0]);
        let reach = [
            ground.half_along - SETBACK_M - 6.0,
            ground.half_across - SETBACK_M - 6.0,
        ];
        let pitch = [reach[0] * 0.56, reach[1] * 0.4];
        let front = [pitch[0] + 4.0, pitch[1] + 4.0];
        let tier = if downtown > 0.15 {
            Tier::MainStreet
        } else {
            Tier::SideStreet
        };

        let edge = SETBACK_M / (ground.half_along * 2.0);
        pave(
            &mut self.flats,
            [
                block.within(edge, edge),
                block.within(1.0 - edge, edge),
                block.within(edge, 1.0 - edge),
                block.within(1.0 - edge, 1.0 - edge),
            ],
            [0.5, PLAZA, 0.0, 0.0],
        );
        let turf = ground.at(0.0, 0.0, pitch[0], pitch[1]);
        pave(
            &mut self.flats,
            [
                turf.at(-pitch[0], -pitch[1], 1.0, 1.0).centre,
                turf.at(pitch[0], -pitch[1], 1.0, 1.0).centre,
                turf.at(-pitch[0], pitch[1], 1.0, 1.0).centre,
                turf.at(pitch[0], pitch[1], 1.0, 1.0).centre,
            ],
            [0.5, PITCH, 0.0, 0.0],
        );

        // Angles run from the long axis towards the gate, which is a quarter turn round.
        let around = |turn: f64, radii: [f64; 2]| {
            let angle = turn * std::f64::consts::TAU;
            let tangent = [-angle.sin() * radii[0], angle.cos() * radii[1]];
            let length = tangent[0].hypot(tangent[1]);
            let spot = ground.at(angle.cos() * radii[0], angle.sin() * radii[1], 1.0, 1.0);
            Lot {
                along: [
                    (ground.along[0] * tangent[0] - ground.along[1] * tangent[1]) / length,
                    (ground.along[1] * tangent[0] + ground.along[0] * tangent[1]) / length,
                ],
                half_along: length * std::f64::consts::PI / f64::from(SEGMENTS) * 1.06,
                ..spot
            }
        };
        for segment in 0..SEGMENTS {
            let turn = (f64::from(segment) + 0.5) / f64::from(SEGMENTS);
            if (turn - 0.25).abs() < 1.6 / f64::from(SEGMENTS) {
                continue;
            }
            let seed = (segment % 2) as f32;
            for level in 0..TIERS {
                let depth = [
                    (reach[0] - front[0]) / f64::from(TIERS),
                    (reach[1] - front[1]) / f64::from(TIERS),
                ];
                let ring = f64::from(level) + 0.5;
                let stand = Lot {
                    half_across: f64::midpoint(depth[0], depth[1]) / 2.0 + 0.2,
                    ..around(turn, [front[0] + depth[0] * ring, front[1] + depth[1] * ring])
                };
                let top = TOP_M * f64::from(level + 1) / f64::from(TIERS);
                push(&mut self.structures, &stand, top, 0.0, [seed, STAND, SEATS, 0.0]);
            }
            let canopy = Lot {
                half_across: 5.5,
                ..around(turn, [reach[0] - 4.5, reach[1] - 4.5])
            };
            push(&mut self.props, &canopy, 0.7, TOP_M + 5.0, [seed, PROP, STEEL, 0.0]);
        }

        for mast in 0..4 {
            let turn = 0.125 + f64::from(mast) * 0.25;
            let foot = around(turn, [reach[0] + 3.0, reach[1] + 3.0]);
            push(
                &mut self.props,
                &Lot {
                    half_along: 0.55,
                    half_across: 0.55,
                    ..foot
                },
                34.0,
                0.0,
                [0.5, PROP, STEEL, 0.0],
            );
            push(
                &mut self.props,
                &Lot {
                    half_along: 3.4,
                    half_across: 0.5,
                    ..foot
                },
                2.4,
                34.0,
                [0.5, PROP, LAMP, 0.0],
            );
        }

        // Kiosks along the two sides of the plaza that flank the gate.
        for kiosk in 0..8_u32 {
            let side = if kiosk % 2 == 0 { -1.0 } else { 1.0 };
            let run = f64::from(kiosk / 2) / 3.0 * 2.0 - 1.0;
            let stall = ground.at(
                side * (ground.half_along - SETBACK_M - 4.0),
                run * (ground.half_across - SETBACK_M - 8.0),
                2.6,
                3.6,
            );
            let mark = self.let_out(Kind::Concession, gate, tier);
            push(
                &mut self.structures,
                &stall,
                GROUND_FLOOR_M + 0.9,
                0.0,
                [block.roll(700 + kiosk) as f32, BUILDING, (kiosk % 6 + 1) as f32, mark],
            );
        }
    }

    /// A row of small trees along each side of a block.
    fn line_street(&mut self, block: &Block, inset: [f64; 4]) {
        for side in 0..4_u32 {
            let chance = block.dice(400 + side) % 100;
            let count = match chance {
                0..50 => 2,
                50..75 => 3,
                _ => 0,
            };
            for tree in 0..count {
                let salt = 410 + side * 20 + tree * 4;
                let run = 0.2 + (f64::from(tree) + 0.5 + (block.roll(salt) - 0.5) * 0.5) / f64::from(count) * 0.6;
                let spot = match side {
                    0 => bilinear(&block.corners, run, inset[2]),
                    1 => bilinear(&block.corners, run, 1.0 - inset[3]),
                    2 => bilinear(&block.corners, inset[0], run),
                    _ => bilinear(&block.corners, 1.0 - inset[1], run),
                };
                self.plant_tree(
                    spot,
                    [1.0, 0.0],
                    1.5 + block.roll(salt + 1) * 0.6,
                    5.0 + block.roll(salt + 2) * 2.5,
                    block.roll(salt + 3),
                );
            }
        }
    }

    /// A trunk under a crown: mostly broadleaves, with firs in stands of their own and here and
    /// there a tree in blossom or turned gold.
    fn plant_tree(&mut self, spot: Point, along: Point, girth: f64, height: f64, seed: f64) {
        let own = (seed * 7919.0).fract();
        let stand = mix(
            SKYLINE_SALT,
            (spot[0] / STAND_M).floor() as i32 as u32,
            (spot[1] / STAND_M).floor() as i32 as u32,
        ) % 100;
        let species = if own < 0.05 || (stand < 24 && own < 0.8) {
            CONIFER
        } else if own > 0.96 {
            BLOSSOM
        } else if own > 0.92 {
            GOLDEN
        } else {
            BROADLEAF
        };
        self.plant(spot, along, girth, height, seed, species);
    }

    /// A tree of a chosen species.
    fn plant(&mut self, spot: Point, along: Point, girth: f64, height: f64, seed: f64, species: f32) {
        // How far the crown spreads for its girth, where it starts and how tall it stands, as
        // shares of the tree's height; then how much of the height is bare trunk.
        let (spread, foot, tall, bole) = match species {
            CONIFER => (0.95, 0.1, 1.15, 0.25),
            GOLDEN => (0.95, 0.2, 0.95, 0.4),
            _ => (1.25, 0.24, 0.8, 0.45),
        };
        let stem = |half: f64| Lot {
            centre: spot,
            along,
            half_along: half,
            half_across: half,
        };
        let seed = seed as f32;
        push(
            &mut self.props,
            &stem(0.27),
            height * bole,
            0.0,
            [seed, PROP, BARK, 0.0],
        );
        push(
            &mut self.crowns,
            &stem(girth * spread),
            height * tall,
            height * foot,
            [seed, TREE, species, 0.0],
        );
    }

    /// A lamp standard: a steel post with a lit head.
    fn stand_lamp(&mut self, spot: Point, along: Point, height: f64) {
        let post = Lot {
            centre: spot,
            along,
            half_along: 0.11,
            half_across: 0.11,
        };
        push(&mut self.props, &post, height, 0.0, [0.3, PROP, STEEL, 0.0]);
        push(
            &mut self.props,
            &post.at(0.0, 0.0, 0.26, 0.26),
            0.34,
            height,
            [0.3, PROP, LAMP, 0.0],
        );
    }

    /// The carnival pier: a timber deck on piles out from the north bank, widening to a head
    /// that carries a big wheel, a carousel, a helter-skelter and a drop tower. `shore` is where
    /// it leaves the bank, pointing across the river, and `reach` how far out it goes.
    fn build_pier(&mut self, shore: &Lot, reach: f64) {
        const STEM_HALF_M: f64 = 9.0;
        const HEAD_HALF_M: f64 = 24.0;
        const HEAD_M: f64 = 26.0;
        let neck = reach - HEAD_M;

        let stem = shore.at((neck - 1.0) / 2.0, 0.0, (neck + 1.0) / 2.0, STEM_HALF_M);
        let head = shore.at(reach - HEAD_M / 2.0, 0.0, HEAD_M / 2.0, HEAD_HALF_M);
        for deck in [&stem, &head] {
            push(&mut self.structures, deck, 0.5, -0.42, [0.3, PROP, RUST, 0.0]);
        }
        for row in 0..3 {
            for pile in 0..5 {
                let under = head.at(
                    (f64::from(row) - 1.0) * (HEAD_M / 2.0 - 1.6),
                    (f64::from(pile) - 2.0) * (HEAD_HALF_M - 1.6) / 2.0,
                    0.45,
                    0.45,
                );
                push(
                    &mut self.props,
                    &under,
                    RIVER_DROP_M,
                    -RIVER_DROP_M - 0.3,
                    [0.3, PROP, BARK, 0.0],
                );
            }
        }
        for along_m in [2.0, neck - 2.0] {
            for side in [-1.0, 1.0] {
                let under = shore.at(along_m, side * (STEM_HALF_M - 1.4), 0.45, 0.45);
                push(
                    &mut self.props,
                    &under,
                    RIVER_DROP_M,
                    -RIVER_DROP_M - 0.3,
                    [0.3, PROP, BARK, 0.0],
                );
            }
        }
        // A rail round the edge, and lamps along it.
        let rails = [
            stem.at(0.0, -STEM_HALF_M, stem.half_along, 0.07),
            stem.at(0.0, STEM_HALF_M, stem.half_along, 0.07),
            head.at(0.0, -HEAD_HALF_M, HEAD_M / 2.0, 0.07),
            head.at(0.0, HEAD_HALF_M, HEAD_M / 2.0, 0.07),
            head.at(HEAD_M / 2.0, 0.0, 0.07, HEAD_HALF_M),
            head.at(
                -HEAD_M / 2.0,
                -(HEAD_HALF_M + STEM_HALF_M) / 2.0,
                0.07,
                (HEAD_HALF_M - STEM_HALF_M) / 2.0,
            ),
            head.at(
                -HEAD_M / 2.0,
                (HEAD_HALF_M + STEM_HALF_M) / 2.0,
                0.07,
                (HEAD_HALF_M - STEM_HALF_M) / 2.0,
            ),
        ];
        for rail in &rails {
            push(&mut self.props, rail, 0.12, 1.0, [0.3, PROP, 0.0, 0.0]);
        }
        for lamp in 0..6 {
            let across_m = (f64::from(lamp) - 2.5) * (HEAD_HALF_M - 0.5) / 2.5;
            self.stand_lamp(head.at(HEAD_M / 2.0 - 0.4, across_m, 0.0, 0.0).centre, shore.along, 4.4);
        }
        for side in [-1.0, 1.0] {
            for along_m in [-HEAD_M / 2.0 + 0.5, 0.0] {
                let spot = head.at(along_m, side * (HEAD_HALF_M - 0.4), 0.0, 0.0).centre;
                self.stand_lamp(spot, shore.along, 4.4);
            }
            self.stand_lamp(
                stem.at(0.0, side * (STEM_HALF_M - 0.4), 0.0, 0.0).centre,
                shore.along,
                4.4,
            );
        }

        // The way in: two posts and a banner between them, with a lamp on each.
        for side in [-1.0, 1.0] {
            let post = shore.at(0.6, side * 5.2, 0.4, 0.4);
            push(&mut self.props, &post, 6.4, 0.0, [0.3, PROP, SEATS, 0.0]);
            push(
                &mut self.props,
                &post.at(0.0, 0.0, 0.5, 0.5),
                0.5,
                6.4,
                [0.3, PROP, LAMP, 0.0],
            );
        }
        push(
            &mut self.props,
            &shore.at(0.6, 0.0, 0.22, 5.6),
            1.5,
            4.7,
            [0.3, PROP, 3.0, 0.0],
        );
        // Stalls under awnings down both sides of the stem.
        for (stall, along_m) in [4.5, 10.0, 15.5].into_iter().enumerate() {
            if along_m + 3.0 > neck {
                continue;
            }
            for (row, side) in [-1.0, 1.0].into_iter().enumerate() {
                let booth = shore.at(along_m, side * (STEM_HALF_M - 2.6), 2.0, 1.7);
                let paint = [1.0, 4.0, 3.0, 5.0][(stall * 2 + row) % 4];
                push(&mut self.structures, &booth, 2.6, 0.08, [0.3, PROP, paint, 0.0]);
                let canvas = if (stall + row) % 2 == 0 { SEATS } else { 0.0 };
                push(
                    &mut self.structures,
                    &booth.at(0.0, 0.0, 2.5, 2.2),
                    1.3,
                    2.68,
                    [0.4, ROOF, canvas, 0.0],
                );
            }
        }

        // The big wheel stands along the pier, so that it faces up and down the river. Its rim
        // and spokes are short lengths, each as wide and as tall as its slope needs.
        let wheel = head.at(0.0, 14.0, 0.5, 0.5);
        let (radius, hub) = (16.0_f64, 18.8_f64);
        const RIM_LENGTHS: u32 = 48;
        let length_m = std::f64::consts::TAU * radius / f64::from(RIM_LENGTHS);
        for part in 0..RIM_LENGTHS {
            let turn = f64::from(part) / f64::from(RIM_LENGTHS) * std::f64::consts::TAU;
            let (out, up) = (turn.sin() * radius, hub + turn.cos() * radius);
            let tall = 0.5 + turn.sin().abs() * length_m;
            push(
                &mut self.props,
                &wheel.at(out, 0.0, 0.25 + turn.cos().abs() * length_m / 2.0, 0.3),
                tall,
                up - tall / 2.0,
                [0.3, PROP, STEEL, 0.0],
            );
            for face in [-1.0, 1.0] {
                push(
                    &mut self.props,
                    &wheel.at(out, face * 0.4, 0.2, 0.12),
                    0.4,
                    up - 0.2,
                    [0.3, PROP, LAMP, 0.0],
                );
            }
            if part % 4 == 0 {
                let paint = [3.0, SEATS, 4.0, 5.0][(part / 4 % 4) as usize];
                push(
                    &mut self.props,
                    &wheel.at(out, 0.0, 1.0, 0.9),
                    1.5,
                    up - 2.3,
                    [0.3, PROP, paint, 0.0],
                );
                for length in 0..8 {
                    let part_out = (f64::from(length) + 0.5) / 8.0;
                    let tall = 0.22 + turn.cos().abs() * radius / 8.0;
                    push(
                        &mut self.props,
                        &wheel.at(out * part_out, 0.0, 0.11 + turn.sin().abs() * radius / 16.0, 0.1),
                        tall,
                        hub + turn.cos() * radius * part_out - tall / 2.0,
                        [0.3, PROP, STEEL, 0.0],
                    );
                }
            }
        }
        for side in [-1.0, 1.0] {
            for step in 0..6 {
                let lean = 5.6 * (1.0 - f64::from(step) / 6.0);
                for foot in [-1.0, 1.0] {
                    push(
                        &mut self.props,
                        &wheel.at(foot * lean, side * 1.2, 0.32, 0.22),
                        hub / 6.0,
                        hub / 6.0 * f64::from(step),
                        [0.3, PROP, STEEL, 0.0],
                    );
                }
            }
        }
        push(
            &mut self.props,
            &wheel.at(0.0, 0.0, 0.7, 1.4),
            1.4,
            hub - 0.7,
            [0.3, PROP, LAMP, 0.0],
        );

        // The carousel.
        // A big top between the wheel and the carousel: striped canvas under a peaked roof.
        let tent = head.at(-5.0, 1.5, 6.5, 5.0);
        push(&mut self.props, &tent, 3.4, 0.08, [0.3, PROP, SEATS, 0.0]);
        push(
            &mut self.structures,
            &tent.at(0.0, 0.0, 7.0, 5.5),
            5.2,
            3.48,
            [0.4, ROOF, 0.0, 0.0],
        );
        push(
            &mut self.props,
            &tent.at(0.0, 0.0, 0.12, 0.12),
            2.6,
            8.6,
            [0.3, PROP, STEEL, 0.0],
        );
        push(
            &mut self.props,
            &tent.at(0.7, 0.0, 0.7, 0.05),
            0.8,
            10.3,
            [0.3, PROP, 3.0, 0.0],
        );

        let carousel = head.at(-5.5, -15.0, 4.2, 4.2);
        push(&mut self.props, &carousel, 0.45, 0.08, [0.3, PROP, 3.0, 0.0]);
        push(
            &mut self.props,
            &carousel.at(0.0, 0.0, 0.5, 0.5),
            3.3,
            0.5,
            [0.3, PROP, SEATS, 0.0],
        );
        push(
            &mut self.structures,
            &carousel.at(0.0, 0.0, 4.7, 4.7),
            2.3,
            3.6,
            [0.4, ROOF, SEATS, 0.0],
        );
        push(
            &mut self.props,
            &carousel.at(0.0, 0.0, 0.3, 0.3),
            0.5,
            5.9,
            [0.3, PROP, LAMP, 0.0],
        );
        for horse in 0..8_u32 {
            let turn = f64::from(horse) / 8.0 * std::f64::consts::TAU;
            push(
                &mut self.props,
                &carousel.at(turn.cos() * 3.1, turn.sin() * 3.1, 0.5, 0.25),
                1.1,
                1.0,
                [0.3, PROP, [0.0, 4.0, 5.0, 1.0][(horse % 4) as usize], 0.0],
            );
        }

        // The helter-skelter: a tower in hoops of two colours, narrowing as it climbs, with
        // every hoop turned an eighth from the one below.
        let tower = head.at(HEAD_M / 2.0 - 4.2, -(HEAD_HALF_M - 4.4), 0.0, 0.0);
        let eighth = std::f64::consts::FRAC_1_SQRT_2;
        let turned = [
            (shore.along[0] - shore.along[1]) * eighth,
            (shore.along[0] + shore.along[1]) * eighth,
        ];
        for hoop in 0..7_u32 {
            let girth = 2.7 - 0.17 * f64::from(hoop);
            let ring = Lot {
                centre: tower.centre,
                along: if hoop % 2 == 0 { shore.along } else { turned },
                half_along: girth,
                half_across: girth,
            };
            push(
                &mut self.props,
                &ring,
                2.0,
                0.08 + 2.0 * f64::from(hoop),
                [0.3, PROP, if hoop % 2 == 0 { SEATS } else { 0.0 }, 0.0],
            );
        }
        push(
            &mut self.structures,
            &tower.at(0.0, 0.0, 2.3, 2.3),
            2.6,
            14.08,
            [0.4, ROOF, 3.0, 0.0],
        );
        push(
            &mut self.props,
            &tower.at(0.0, 0.0, 0.3, 0.3),
            0.6,
            16.7,
            [0.3, PROP, LAMP, 0.0],
        );

        // The drop tower, at the very end: a mast, the ring of seats part way up it, and a light.
        let mast = head.at(HEAD_M / 2.0 - 3.0, -5.0, 0.0, 0.0);
        push(
            &mut self.props,
            &mast.at(0.0, 0.0, 0.5, 0.5),
            27.0,
            0.08,
            [0.3, PROP, STEEL, 0.0],
        );
        push(
            &mut self.props,
            &mast.at(0.0, 0.0, 1.9, 1.9),
            1.3,
            16.5,
            [0.3, PROP, 4.0, 0.0],
        );
        push(
            &mut self.props,
            &mast.at(0.0, 0.0, 1.0, 1.0),
            0.5,
            2.0,
            [0.3, PROP, 3.0, 0.0],
        );
        push(
            &mut self.props,
            &mast.at(0.0, 0.0, 0.75, 0.75),
            0.8,
            27.08,
            [0.3, PROP, LAMP, 0.0],
        );
    }

    /// A park in a corner between the river and two streets: a fountain in a paved round with a
    /// walk to it from each side, a bandstand, a playground and a pitch for food vans in the
    /// three corners, blossom round the fountain and shade trees along the streets. `corners`
    /// are the two ends of its river side and then the corner behind them.
    fn lay_riverside_park(&mut self, corners: [Point; 3], seed: u32) {
        // The river side has only the embankment beyond it; the other two have streets.
        let [a, b, c] = inset(corners, [1.5, 8.5, 8.5]);
        let sides = [distance(b, c), distance(c, a), distance(a, b)];
        let round_the_edge: f64 = sides.iter().sum();
        let area = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0;
        let inradius = 2.0 * area / round_the_edge;
        if inradius < 11.0 {
            return;
        }
        // The middle of the park is the point as far from all three sides as it can be.
        let middle = [0, 1].map(|axis| (sides[0] * a[axis] + sides[1] * b[axis] + sides[2] * c[axis]) / round_the_edge);
        let river = [(b[0] - a[0]) / sides[2], (b[1] - a[1]) / sides[2]];
        let paved = (inradius - 4.0).min(6.2);
        let round = Lot {
            centre: middle,
            along: river,
            half_along: paved,
            half_across: paved,
        };
        let toward = |to: Point, metres: f64| {
            let span = distance(middle, to);
            [
                middle[0] + (to[0] - middle[0]) / span * metres,
                middle[1] + (to[1] - middle[1]) / span * metres,
            ]
        };
        let roll = |salt: u32| f64::from(mix(seed, 0x5041_524B, salt)) / 4_294_967_296.0;

        // Paving is laid as slabs rather than as ground, because new ground would move every
        // building along in the pack and the parcels with them.
        push(&mut self.props, &round, 0.07, 0.0, [0.3, PROP, CONCRETE, 0.0]);
        let gates = [
            [f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1])],
            [f64::midpoint(b[0], c[0]), f64::midpoint(b[1], c[1])],
            [f64::midpoint(c[0], a[0]), f64::midpoint(c[1], a[1])],
        ];
        for (walk, gate) in gates.into_iter().enumerate() {
            // The walks to the streets run on out to the pavement.
            let span = distance(middle, gate);
            let gate = toward(gate, span + if walk == 0 { 1.0 } else { 4.0 });
            let reach = distance(middle, gate);
            let run = [(gate[0] - middle[0]) / reach, (gate[1] - middle[1]) / reach];
            let flags = Lot {
                centre: [f64::midpoint(middle[0], gate[0]), f64::midpoint(middle[1], gate[1])],
                along: run,
                half_along: reach / 2.0,
                half_across: 1.5,
            };
            push(&mut self.props, &flags, 0.06, 0.0, [0.3, PROP, CONCRETE, 0.0]);
            let side = [-run[1] * 1.5, run[0] * 1.5];
            let spot = toward(gate, span * 0.82);
            self.stand_lamp([spot[0] + side[0] * 1.6, spot[1] + side[1] * 1.6], river, 4.2);
        }

        // The fountain: a basin, the water in it, and a column with a bowl.
        push(
            &mut self.props,
            &round.at(0.0, 0.0, 2.7, 2.7),
            0.7,
            0.0,
            [0.3, PROP, CONCRETE, 0.0],
        );
        push(
            &mut self.props,
            &round.at(0.0, 0.0, 2.3, 2.3),
            0.1,
            0.7,
            [0.3, PROP, 4.0, 0.0],
        );
        push(
            &mut self.props,
            &round.at(0.0, 0.0, 0.4, 0.4),
            2.5,
            0.7,
            [0.3, PROP, CONCRETE, 0.0],
        );
        push(
            &mut self.props,
            &round.at(0.0, 0.0, 0.95, 0.95),
            0.25,
            2.0,
            [0.3, PROP, CONCRETE, 0.0],
        );

        // Toward each corner, a bench on the paving and a bed of flowers behind it.
        for (bed, corner) in [a, b, c].into_iter().enumerate() {
            let out = toward(corner, 1.0);
            let facing = Lot {
                centre: middle,
                along: [-(out[1] - middle[1]), out[0] - middle[0]],
                half_along: 0.0,
                half_across: 0.0,
            };
            push(
                &mut self.props,
                &facing.at(0.0, -(paved - 1.0), 0.95, 0.3),
                0.5,
                0.0,
                [0.3, PROP, BARK, 0.0],
            );
            push(
                &mut self.props,
                &facing.at(0.0, -(paved + 1.5), 2.2, 0.8),
                0.4,
                0.0,
                [0.3, PROP, [1.0, 3.0, 5.0][bed], 0.0],
            );
        }

        // By the bridge, a bandstand: a plinth, eight posts and a roof.
        let stand = Lot {
            centre: toward(b, distance(middle, b) * 0.52),
            along: river,
            half_along: 3.3,
            half_across: 3.3,
        };
        push(&mut self.props, &stand, 0.8, 0.0, [0.3, PROP, CONCRETE, 0.0]);
        for post in 0..8_u32 {
            let turn = f64::from(post) / 8.0 * std::f64::consts::TAU;
            push(
                &mut self.props,
                &stand.at(turn.cos() * 2.9, turn.sin() * 2.9, 0.13, 0.13),
                3.0,
                0.8,
                [0.3, PROP, 0.0, 0.0],
            );
        }
        push(
            &mut self.structures,
            &stand.at(0.0, 0.0, 3.9, 3.9),
            2.1,
            3.8,
            [0.4, ROOF, SAGE, 0.0],
        );
        push(
            &mut self.props,
            &stand.at(0.0, 0.0, 0.25, 0.25),
            0.5,
            5.9,
            [0.3, PROP, LAMP, 0.0],
        );

        // Upstream, a playground; at the back, two food vans under their awnings.
        let play = toward(a, distance(middle, a) * 0.58);
        self.furnish_playground(&Lot {
            centre: play,
            along: [
                -(play[1] - middle[1]) / distance(middle, play),
                (play[0] - middle[0]) / distance(middle, play),
            ],
            half_along: 5.5,
            half_across: 2.4,
        });
        let pitch = toward(c, distance(middle, c) * 0.58);
        let kerb = [
            -(pitch[1] - middle[1]) / distance(middle, pitch),
            (pitch[0] - middle[0]) / distance(middle, pitch),
        ];
        for (van, along_m) in [-3.4, 3.4].into_iter().enumerate() {
            let at = [pitch[0] + kerb[0] * along_m, pitch[1] + kerb[1] * along_m];
            self.park_car(at, kerb, [0x0000_2300_u32, 0x0000_9518][van]);
            let van_lot = Lot {
                centre: at,
                along: kerb,
                half_along: 0.0,
                half_across: 0.0,
            };
            push(
                &mut self.props,
                &van_lot.at(0.0, 1.7, 2.1, 0.9),
                0.12,
                2.0,
                [0.3, PROP, [SEATS, 3.0][van], 0.0],
            );
        }

        // Blossom in a ring round the fountain, wherever nothing else stands.
        let features = [stand.centre, play, pitch];
        for tree in 0..12_u32 {
            let turn = (f64::from(tree) + 0.5) / 12.0 * std::f64::consts::TAU;
            let spot = [
                middle[0] + turn.cos() * (paved + 4.6),
                middle[1] + turn.sin() * (paved + 4.6),
            ];
            let on_a_walk = gates.iter().any(|&gate| from_line(middle, gate, spot) < 3.4);
            let taken = features.iter().any(|&place| distance(place, spot) < 7.0);
            if !on_a_walk && !taken && inside(&[a, b, c], spot) {
                self.plant(spot, river, 2.0, 5.6 + roll(tree) * 1.4, roll(tree + 40), BLOSSOM);
            }
        }
        // Shade trees inside the two street sides, leaving the gates clear.
        for (side, (from, to)) in [(b, c), (c, a)].into_iter().enumerate() {
            let trees = (distance(from, to) / 8.5) as u32;
            for tree in 0..=trees {
                let part = f64::from(tree) / f64::from(trees.max(1));
                let spot = [from[0] + (to[0] - from[0]) * part, from[1] + (to[1] - from[1]) * part];
                let salt = side as u32 * 50 + tree;
                if distance(spot, gates[side + 1]) > 4.5 && features.iter().all(|&place| distance(place, spot) > 6.0) {
                    let species = if roll(80 + salt) > 0.8 { GOLDEN } else { BROADLEAF };
                    self.plant(
                        spot,
                        river,
                        2.3 + roll(100 + salt) * 0.8,
                        7.5 + roll(120 + salt) * 3.5,
                        roll(140 + salt),
                        species,
                    );
                }
            }
        }
    }

    /// A car left in a parking bay: its body and the glass above, in one of a dozen paints.
    fn park_car(&mut self, at: Point, nose: Point, dice: u32) {
        let (half_long, half_wide, body, glass) = match dice % 5 {
            0 => (2.45, 0.98, 1.0, 0.7),
            1 => (2.0, 0.9, 0.84, 0.6),
            _ => (2.3, 0.92, 0.8, 0.58),
        };
        let car = Lot {
            centre: at,
            along: nose,
            half_along: half_long,
            half_across: half_wide,
        };
        let paint = (dice >> 3) % 12;
        let paint = if paint as f32 == BUS_YELLOW { 0.0 } else { paint as f32 };
        let seed = (dice >> 8 & 255) as f32 / 255.0;
        push(&mut self.props, &car, body, 0.0, [seed, BODY, paint, 0.0]);
        push(
            &mut self.props,
            &car.at(-0.2 * half_long, 0.0, 0.58 * half_long, half_wide - 0.08),
            glass,
            body,
            [seed, CABIN, paint, 0.0],
        );
    }

    /// Cars nose to the kerb along the north side of a car park, between `from` and `to` of
    /// its width, wherever a bay is free of the trees at `planted`. The bays are the ones the
    /// yard's shader paints: 3.2 m apart from the middle of the yard.
    fn fill_bays(&mut self, block: &Block, from: f64, to: f64, planted: &[f64], salt: u32) {
        const BAY_M: f64 = 3.2;
        const IN_M: f64 = 4.4;
        let ground = block.ground();
        let width = f64::midpoint(distance(ground[0], ground[1]), distance(ground[2], ground[3]));
        let depth = f64::midpoint(distance(ground[0], ground[2]), distance(ground[1], ground[3]));
        let bays = (width / BAY_M / 2.0).floor() as i32;
        for bay in -bays..bays {
            let s = 0.5 + (f64::from(bay) + 0.5) * BAY_M / width;
            let dice = block.dice(salt + (bay + bays) as u32);
            let shaded = planted.iter().any(|tree| (tree - s).abs() * width < 2.4);
            if s < from || s > to || shaded || dice % 100 >= 55 {
                continue;
            }
            let (kerb, aisle) = (block.within(s, 0.0), block.within(s, 1.0));
            let run = distance(kerb, aisle);
            let way = if dice & 128 == 0 { 1.0 } else { -1.0 };
            let nose = [(aisle[0] - kerb[0]) / run * way, (aisle[1] - kerb[1]) / run * way];
            self.park_car(block.within(s, IN_M / depth), nose, dice >> 8);
        }
    }

    /// A stair hut, a few air-conditioning units and the occasional water tank.
    fn clutter_roof(&mut self, block: &Block, roof: &Lot, top: f64, salt: u32) {
        if roof.half_along < 4.5 || roof.half_across < 4.5 {
            return;
        }
        let at = |along_m, across_m, half_along, half_across| roof.at(along_m, across_m, half_along, half_across);
        let side = |extra: u32| if block.dice(salt + extra) & 1 == 0 { -1.0 } else { 1.0 };
        let seed = block.roll(salt + 2) as f32;

        let hut = at(
            side(0) * (roof.half_along - 3.2),
            side(1) * (roof.half_across - 3.4),
            1.7,
            2.1,
        );
        push(&mut self.props, &hut, 2.7, top, [seed, PROP, CONCRETE, 0.0]);

        for unit in 0..block.dice(salt + 3) % 3 {
            let along_m = (block.roll(salt + 4 + unit) - 0.5) * 2.0 * (roof.half_along - 2.4);
            let across_m = (block.roll(salt + 7 + unit) - 0.5) * 2.0 * (roof.half_across - 2.4);
            push(
                &mut self.props,
                &at(along_m, across_m, 1.0, 0.75),
                1.1,
                top,
                [seed, PROP, CONCRETE, 0.0],
            );
        }

        if block.dice(salt + 8) % 100 < 18 {
            let tank = at(
                -side(0) * (roof.half_along - 3.0),
                -side(1) * (roof.half_across - 3.0),
                1.5,
                1.5,
            );
            let paint = if block.dice(salt + 9) & 1 == 0 {
                TANK
            } else {
                TERRACOTTA
            };
            push(&mut self.props, &tank, 3.2, top, [seed, PROP, paint, 0.0]);
        }
    }
}

fn push(out: &mut Vec<f32>, lot: &Lot, height: f64, base: f64, style: [f32; 4]) {
    out.extend_from_slice(&[
        lot.centre[0] as f32,
        lot.centre[1] as f32,
        lot.along[0] as f32,
        lot.along[1] as f32,
        lot.half_along as f32,
        lot.half_across as f32,
        height as f32,
        base as f32,
    ]);
    out.extend_from_slice(&style);
}

fn pave(out: &mut Vec<f32>, corners: [Point; 4], style: [f32; 4]) {
    out.extend(corners.iter().flatten().map(|&value| value as f32));
    out.extend_from_slice(&style);
}

/// The corner of the block closest to `point`, as a node of the street network.
fn nearest(corners: &[Point; 4], nodes: [u16; 4], point: Point) -> u16 {
    let mut best = 0;
    for corner in 1..4 {
        if distance(corners[corner], point) < distance(corners[best], point) {
            best = corner;
        }
    }
    nodes[best]
}

fn bilinear(corners: &[Point; 4], s: f64, t: f64) -> Point {
    let mix = |axis: usize| {
        (1.0 - s) * (1.0 - t) * corners[0][axis]
            + s * (1.0 - t) * corners[1][axis]
            + (1.0 - s) * t * corners[2][axis]
            + s * t * corners[3][axis]
    };
    [mix(0), mix(1)]
}

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How far a point is from the nearest part of a straight line between two others.
fn from_line(from: Point, to: Point, point: Point) -> f64 {
    let run = [to[0] - from[0], to[1] - from[1]];
    let along = ((point[0] - from[0]) * run[0] + (point[1] - from[1]) * run[1]) / (run[0] * run[0] + run[1] * run[1]);
    let along = along.clamp(0.0, 1.0);
    distance([from[0] + run[0] * along, from[1] + run[1] * along], point)
}

/// A triangle with each side moved in by so many metres: the side from its first corner to its
/// second, then from the second to the third, then from the third back to the first.
fn inset(triangle: [Point; 3], by: [f64; 3]) -> [Point; 3] {
    let middle = [
        (triangle[0][0] + triangle[1][0] + triangle[2][0]) / 3.0,
        (triangle[0][1] + triangle[1][1] + triangle[2][1]) / 3.0,
    ];
    // Each side as a point on it once moved, and the way it runs.
    let moved = |side: usize| {
        let (from, to) = (triangle[side], triangle[(side + 1) % 3]);
        let span = distance(from, to);
        let run = [(to[0] - from[0]) / span, (to[1] - from[1]) / span];
        let mut inward = [-run[1], run[0]];
        if (middle[0] - from[0]) * inward[0] + (middle[1] - from[1]) * inward[1] < 0.0 {
            inward = [run[1], -run[0]];
        }
        ([from[0] + inward[0] * by[side], from[1] + inward[1] * by[side]], run)
    };
    let meet = |first: usize, second: usize| {
        let ((p, r), (q, s)) = (moved(first), moved(second));
        let along = ((q[0] - p[0]) * s[1] - (q[1] - p[1]) * s[0]) / (r[0] * s[1] - r[1] * s[0]);
        [p[0] + r[0] * along, p[1] + r[1] * along]
    };
    [meet(2, 0), meet(0, 1), meet(1, 2)]
}

/// Whether a point lies inside a triangle.
fn inside(triangle: &[Point; 3], point: Point) -> bool {
    let turn =
        |from: Point, to: Point| (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0]);
    let turns = [
        turn(triangle[0], triangle[1]),
        turn(triangle[1], triangle[2]),
        turn(triangle[2], triangle[0]),
    ];
    turns.iter().all(|&turn| turn >= 0.0) || turns.iter().all(|&turn| turn <= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityConfig;

    #[test]
    fn the_same_city_always_grows_the_same_skyline() {
        let city = City::generate(CityConfig::small(31));
        assert_eq!(Skyline::generate(&city), Skyline::generate(&city));

        let elsewhere = City::generate(CityConfig::small(32));
        assert_ne!(Skyline::generate(&city).boxes, Skyline::generate(&elsewhere).boxes);
    }

    #[test]
    fn everything_is_drawable() {
        let skyline = Skyline::generate(&City::generate(CityConfig::crumbtown(1)));
        let flats = skyline.flats as usize;

        assert!(flats > 0 && skyline.structures > 0);
        assert!(flats + (skyline.structures as usize) < skyline.total());
        assert!(skyline.boxes.iter().all(|value| value.is_finite()));
        for placed in &skyline.boxes.as_chunks::<FLOATS_PER_BOX>().0[flats..] {
            let direction = placed[2].hypot(placed[3]);
            assert!((direction - 1.0).abs() < 1e-3);
            assert!(placed[4] > 0.0 && placed[5] > 0.0 && placed[6] > 0.0);
            // Only what stands in the river starts below the street.
            assert!(f64::from(placed[7]) >= -RIVER_DROP_M - 0.5);
        }
    }

    #[test]
    fn crowns_come_last_and_stand_on_trunks() {
        let skyline = Skyline::generate(&City::generate(CityConfig::crumbtown(1)));
        let boxes = &skyline.boxes.as_chunks::<FLOATS_PER_BOX>().0[skyline.flats as usize..];

        let crowns = boxes.iter().rev().take_while(|placed| placed[9] == TREE).count();
        assert!(crowns > 10_000, "{crowns} crowns");
        assert!(boxes[..boxes.len() - crowns].iter().all(|placed| placed[9] != TREE));
        for species in [BROADLEAF, CONIFER, BLOSSOM, GOLDEN] {
            let grown = boxes.iter().filter(|placed| placed[9] == TREE && placed[10] == species);
            assert!(grown.count() > 200);
        }
        assert!(boxes.iter().filter(|placed| placed[9] == BODY).count() > 100);
    }

    #[test]
    fn the_river_is_water_from_edge_to_edge() {
        let city = City::generate(CityConfig::crumbtown(1));
        let skyline = Skyline::generate(&city);

        let water = skyline.boxes.as_chunks::<FLOATS_PER_BOX>().0[..skyline.flats as usize]
            .iter()
            .filter(|flat| flat[9] == WATER)
            .count();
        assert_eq!(water, city.river.len() - 1);
        assert!(water > 200);
    }

    #[test]
    fn every_kind_of_parcel_is_to_let() {
        let city = City::generate(CityConfig::crumbtown(1));
        let skyline = Skyline::generate(&city);

        assert!(
            (500..1_000).contains(&skyline.parcels.len()),
            "{} parcels",
            skyline.parcels.len()
        );
        for tier in [Tier::SideStreet, Tier::MainStreet, Tier::MarketSquare] {
            assert!(skyline.parcels.iter().any(|parcel| parcel.tier == tier));
        }
        for kind in Kind::ALL {
            let count = skyline.parcels.iter().filter(|parcel| parcel.kind == kind).count();
            assert!(count >= 8, "{count} of {kind:?}");
        }
        for parcel in &skyline.parcels {
            assert!(usize::from(parcel.door) < city.nodes.len());

            let placed = &skyline.boxes[parcel.building as usize * FLOATS_PER_BOX..][..FLOATS_PER_BOX];
            assert_eq!(placed[11], parcel.kind.mark());
            if parcel.kind == Kind::Yard {
                assert!(parcel.building < skyline.flats);
                assert_eq!(placed[9], YARD);
            } else {
                assert!((skyline.flats..skyline.flats + skyline.structures).contains(&parcel.building));
            }
        }
    }

    /// The database knows parcels by their numbers, so scenery may change but this list may not.
    #[test]
    fn scenery_does_not_renumber_the_parcels() {
        let skyline = Skyline::generate(&City::generate(CityConfig::crumbtown(1)));
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for parcel in &skyline.parcels {
            let fields = [
                u64::from(parcel.building),
                u64::from(parcel.door),
                parcel.tier as u64,
                parcel.kind as u64,
            ];
            for field in fields {
                hash = (hash ^ field).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        assert_eq!((skyline.parcels.len(), hash), (966, 10_085_866_010_506_851_325));
    }

    #[test]
    fn the_pack_is_laid_out_for_the_browser() {
        let skyline = Skyline::generate(&City::generate(CityConfig::small(31)));
        let bytes = skyline.to_bytes();

        assert_eq!(&bytes[..4], b"LOTS");
        assert_eq!(bytes[8..12], skyline.flats.to_le_bytes());
        assert_eq!(bytes[12..16], skyline.structures.to_le_bytes());
        assert_eq!(bytes.len(), 24 + skyline.boxes.len() * 4 + skyline.parcels.len() * 8);
        assert_eq!(bytes[24..28], skyline.boxes[0].to_le_bytes());
    }
}
