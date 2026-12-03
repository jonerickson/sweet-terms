//! Everything standing on the city's blocks, and what in it can be leased.
//!
//! The skyline is grown from the street network alone. Its geometry is for looking at, so it uses
//! floating point freely. Which lots are parcels, and their kinds, are decided by integer hashes,
//! but not everything a parcel is: its tier and its block's land use follow `density`, and its door
//! is the `nearest` corner of its block, and those are `f64` arithmetic. `density` in particular
//! calls `exp`, `hypot` and `powi`, so a different maths library could move a block that sits on a
//! threshold from one zone or tier to the next; and through [`density_at_nodes`] the same goes for
//! where the simulation's citizens work.
//!
//! Layout as shipped to browsers, little-endian: `"LOTS"`, version `u16`, two bytes of padding,
//! flat count `u32`, structure count `u32`, total count `u32`, parcel count `u32`; then twelve
//! `f32` for each flat and box, exactly as the shaders read them; then per parcel the flat or box it
//! is `u32`, its door node `u16`, tier `u8` and kind `u8`.

mod attractions;
mod blocks;
mod geometry;
mod parks;

use std::collections::HashMap;

use crate::city::{self, City, Node, RIVER_BANK_M, Road, STADIUM_BLOCKS};
use crate::protocol::put_f32s;
use crate::rng::mix;
use geometry::{
    Block, Lot, Point, bilinear, distance, from_line, heading, inset, inside, midpoint, nearest, pave, push,
};

pub const FLOATS_PER_BOX: usize = 12;

const MAGIC: &[u8; 4] = b"LOTS";
const VERSION: u16 = 2;

const UNITS_PER_M: f64 = city::UNITS_PER_M as f64;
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

// Palette entries of the building shader: those of the eight fondant colours that scenery is
// painted in by name, then the rest.
const CREAM: f32 = 0.0;
const ROSE: f32 = 1.0;
const LEMON: f32 = 3.0;
const AQUA: f32 = 4.0;
const LILAC: f32 = 5.0;
const PEACH: f32 = 6.0;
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

/// The skyline is laid out in metres from the middle of the city; the city itself measures in
/// units from its north-west corner.
#[derive(Clone, Copy)]
struct Frame {
    /// The middle of the city, in the city's units.
    centre: f64,
}

impl Frame {
    fn of(city: &City) -> Self {
        let extent = city.nodes.iter().map(|node| node.x.max(node.y)).max().unwrap_or(0);
        Self {
            centre: f64::from(extent) / 2.0,
        }
    }

    fn metres(self, x: f64, y: f64) -> Point {
        [(x - self.centre) / UNITS_PER_M, (y - self.centre) / UNITS_PER_M]
    }

    fn node(self, node: Node) -> Point {
        self.metres(f64::from(node.x), f64::from(node.y))
    }

    /// How far the middle of the city is from its corner, in metres.
    fn middle_m(self) -> f64 {
        self.centre / UNITS_PER_M
    }

    /// A place in the skyline as the city measures it, in metres from its corner.
    fn in_city(self, at: Point) -> [f64; 2] {
        [at[0] + self.middle_m(), at[1] + self.middle_m()]
    }
}

/// How built-up the city is at each of its intersections, from 0 in the fields to 1 downtown.
pub fn density_at_nodes(city: &City) -> Vec<f64> {
    let frame = Frame::of(city);
    city.nodes.iter().map(|&node| density(frame.node(node))).collect()
}

fn south_bank(city: &City, node: u16) -> bool {
    let node = city.nodes[usize::from(node)];
    city.bank([f64::from(node.x) / UNITS_PER_M, f64::from(node.y) / UNITS_PER_M])
        .is_some_and(|bank| bank.offset > 0.0)
}

/// The middle of the river abreast of a place, the way across it to the south bank, and half
/// its width.
fn abreast(city: &City, frame: Frame, x: f64) -> Option<(Point, Point, f64)> {
    let bank = city.bank([x + frame.middle_m(), 0.0])?;
    let level = bank.slope.hypot(1.0);
    let middle = [x, -bank.offset * level - frame.middle_m()];
    Some((middle, [-bank.slope / level, 1.0 / level], bank.half))
}

fn wet(city: &City, column: u16, row: u16) -> bool {
    column + 1 < city.config.columns && row + 1 < city.config.rows && city.is_water(column, row)
}

/// The city is zoned the way a planner would zone it: what a block is for follows from how
/// central it is and from the roads that pass it.
fn zone(city: &City, block: &Block, (column, row): (u16, u16), density: f64, busiest: Road, riverside: bool) -> Land {
    let (columns, rows) = (city.config.columns, city.config.rows);
    let from_middle = |at: u16, count: u16| {
        let middle = f64::from(count - 2) / 2.0;
        (f64::from(at) - middle).abs() / middle
    };
    let outskirts = from_middle(column, columns).max(from_middle(row, rows));
    let cluster = mix(block.seed, u32::from(row / 2) * 1024 + u32::from(column / 2), 11) % 100;

    let planned = city.highway.is_some();
    let site = |column_32nds: u16, row_32nds: u16| (columns * column_32nds / 32, rows * row_32nds / 32);
    let on_site = |(first_column, first_row): (u16, u16), blocks: u16| {
        (first_column..first_column + blocks).contains(&column) && (first_row..first_row + blocks).contains(&row)
    };
    let quarter = |(first_column, first_row): (u16, u16)| {
        on_site((first_column, first_row), 2).then(|| u32::from(column - first_column) + 2 * u32::from(row - first_row))
    };
    if let Some(quarter) = quarter(site(27, 3)).filter(|_| planned) {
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
    } else if density < 0.25 && works(block.within(0.5, 0.5)) + f64::from(cluster) * 0.003 > 0.5 {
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
    }
}

impl Skyline {
    pub fn generate(city: &City) -> Self {
        let frame = Frame::of(city);
        let metres = |node: u16| frame.node(city.nodes[usize::from(node)]);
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

        // The waterfront is where the highway crosses the river: a park in the corner the
        // bridge makes with the south bank, upstream, and a pier off the north bank, downstream.
        let crossing = city
            .edges
            .iter()
            .step_by(2)
            .zip(&city.roads)
            .find(|&(street, &road)| {
                road == Road::Highway && south_bank(city, street.from) != south_bank(city, street.to)
            })
            .map(|(street, _)| {
                if south_bank(city, street.to) {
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
            .filter(|&node| south_bank(city, node) && node != south)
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
                if wet(city, column, row) {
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
                            .bank(frame.in_city(spot))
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
                let density = density(block.within(0.5, 0.5));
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
                let riverside = (column > 0 && wet(city, column - 1, row))
                    || wet(city, column + 1, row)
                    || (row > 0 && wet(city, column, row - 1))
                    || wet(city, column, row + 1);
                let land = zone(city, &block, (column, row), density, busiest, riverside);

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

        builder.lay_river(city, frame);
        let bridges = builder.span_bridges(city, frame);

        // Everything on the waterfront is scenery added after the rest, so that it renumbers nothing.
        let pier = crossing.and_then(|(north, south)| {
            let x = f64::midpoint(metres(north)[0], metres(south)[0]) + PIER_DOWNSTREAM_M;
            let (middle, across, half) = abreast(city, frame, x)?;
            let shore = Lot::square(
                [middle[0] - across[0] * half, middle[1] - across[1] * half],
                across,
                0.0,
            );
            Some((shore, half * PIER_REACH))
        });
        if let Some((shore, reach)) = pier {
            builder.build_pier(&shore, reach);
        }
        if let Some(park) = riverside_park {
            builder.lay_riverside_park(park, seed);
        }
        builder.light_quays(city, frame, &bridges, pier.map(|(shore, _)| shore.centre));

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

        put_f32s(&mut bytes, &self.boxes);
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

    /// The river, from edge to edge of the city.
    fn lay_river(&mut self, city: &City, frame: Frame) {
        let place = |x: i32, y: i32| frame.metres(f64::from(x), f64::from(y));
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
            pave(&mut self.flats, corners, [0.0, WATER, 3.0, 0.0]);
        }
    }

    /// A bridge wherever a street crosses the river. Returns each one's two ends and half its width.
    fn span_bridges(&mut self, city: &City, frame: Frame) -> Vec<(Point, Point, f64)> {
        let metres = |node: u16| frame.node(city.nodes[usize::from(node)]);
        let mut bridges = Vec::new();
        for (street, &road) in city.edges.iter().step_by(2).zip(&city.roads) {
            if south_bank(city, street.from) != south_bank(city, street.to) {
                bridges.push((metres(street.from), metres(street.to), road.half_width_m()));
                let (from, to) = if south_bank(city, street.to) {
                    (metres(street.from), metres(street.to))
                } else {
                    (metres(street.to), metres(street.from))
                };
                let river = city.bank(frame.in_city(midpoint(from, to)));
                let (offset, water) = river.map_or((0.0, 20.0), |river| (river.offset, river.half));
                self.span_bridge(from, to, road.half_width_m(), -offset, water);
            }
        }
        bridges
    }

    /// Lamps along both embankments, except where a bridge lands or the pier leaves the bank.
    fn light_quays(&mut self, city: &City, frame: Frame, bridges: &[(Point, Point, f64)], pier: Option<Point>) {
        let edge = frame.middle_m() - 40.0;
        let lamps = (edge * 2.0 / QUAY_LAMP_M) as u32;
        for lamp in 0..lamps {
            let x = -edge + (f64::from(lamp) + 0.5) * QUAY_LAMP_M;
            let Some((middle, across, half)) = abreast(city, frame, x) else {
                continue;
            };
            for side in [-1.0, 1.0] {
                let out = side * (half + 1.3);
                let spot = [middle[0] + across[0] * out, middle[1] + across[1] * out];
                let on_a_bridge = bridges
                    .iter()
                    .any(|&(from, to, half_width)| from_line(from, to, spot) < half_width + 5.0);
                let at_the_pier = pier.is_some_and(|shore| distance(shore, spot) < 12.0);
                if !on_a_bridge && !at_the_pier {
                    self.stand_lamp(spot, across, 5.2);
                }
            }
        }
    }

    /// A plain box of scenery in one paint.
    fn prop(&mut self, lot: &Lot, height: f64, base: f64, paint: f32) {
        push(&mut self.props, lot, height, base, [0.3, PROP, paint, 0.0]);
    }

    /// A body with a roof over it that overhangs the walls: two structures, the body first.
    fn roofed(&mut self, lot: &Lot, height: f64, body: [f32; 4], overhang: f64, rise: f64, roof: [f32; 4]) {
        push(&mut self.structures, lot, height, 0.0, body);
        push(
            &mut self.structures,
            &lot.at(0.0, 0.0, lot.half_along + overhang, lot.half_across + overhang),
            rise,
            height,
            roof,
        );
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

    /// Lets the next structure pushed if it is to be let, and marks it either way.
    fn let_if(&mut self, to_let: bool, kind: Kind, door: u16, tier: Tier) -> f32 {
        if to_let { self.let_out(kind, door, tier) } else { 0.0 }
    }

    /// A lamp standard, as they stand along the quays.
    fn stand_lamp(&mut self, spot: Point, along: Point, height: f64) {
        self.stand_light(spot, along, height, 0.11, [0.26, 0.26, 0.34]);
    }

    /// A light on a steel post so thick from its middle. `head` is the lit head: half its length,
    /// half its width, and its height.
    fn stand_light(&mut self, spot: Point, along: Point, height: f64, post: f64, head: [f64; 3]) {
        let post = Lot::square(spot, along, post);
        self.prop(&post, height, 0.0, STEEL);
        self.prop(&post.at(0.0, 0.0, head[0], head[1]), head[2], height, LAMP);
    }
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
