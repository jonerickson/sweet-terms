//! What is built on a block: town, houses, shops, works and the city's institutions.

use super::*;

impl Builder {
    /// Town: shops under flats and offices, rising to towers where downtown pulls hardest.
    pub(super) fn build_block(
        &mut self,
        block: &Block,
        nodes: [u16; 4],
        district: u32,
        density: f64,
        tier: Tier,
        odds: u32,
    ) {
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
                    (2.0 + block.roll(salt + 1) * 3.0 + density * (5.0 + block.roll(salt + 2).powi(2) * 34.0)).round();
                let height = GROUND_FLOOR_M + floors * FLOOR_M + PARAPET_M;
                let palette = if block.dice(salt + 3) % 100 < 40 {
                    district
                } else {
                    block.dice(salt + 4) % 8
                } as f32;
                let seed = block.roll(salt + 5) as f32;

                let door = nearest(&block.corners, nodes, lot.centre);
                let shopfront = self.let_if(block.dice(salt + 9).is_multiple_of(odds), Kind::Shopfront, door, tier);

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
                    let office = self.let_if(block.dice(salt + 7).is_multiple_of(14), Kind::Office, door, tier);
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

    /// Suburb: houses with pitched roofs in gardens, and now and then a shop on the corner.
    pub(super) fn settle_block(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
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
                self.roofed(
                    &house,
                    eaves,
                    [seed, HOUSE, (block.dice(salt + 4) % 8) as f32, 0.0],
                    0.45,
                    house.half_across * (0.55 + block.roll(salt + 11) * 0.3),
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

    /// Terraces: joined houses in two rows, back to back across their gardens, with now and
    /// then a shop at the end of a row.
    pub(super) fn build_terraces(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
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
                self.roofed(
                    &joined,
                    eaves,
                    [seed, HOUSE, (block.dice(salt + 2) % 8) as f32, 0.0],
                    0.3,
                    joined.half_across.min(joined.half_along) * 0.7,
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

    /// A shopping centre: a hall of shops and an anchor store in the middle of their car park.
    pub(super) fn build_mall(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, YARD, 0.0, 0.0]);
        let door = nodes[(block.dice(5) % 4) as usize];
        let paint = (block.dice(6) % 8) as f32;

        let units = 4 + block.dice(7) % 3;
        for unit in 0..units {
            let salt = 100 + unit * 8;
            let run = |at: u32| 0.12 + 0.5 * f64::from(at) / f64::from(units);
            let lot = block.lot([run(unit), run(unit + 1)], [0.34, 0.7]);
            let shop = lot.at(0.0, 0.0, lot.half_along + GAP_M * 0.9, lot.half_across + GAP_M * 0.9);
            let mark = self.let_if(block.dice(salt).is_multiple_of(3), Kind::MallUnit, door, tier);
            push(
                &mut self.structures,
                &shop,
                GROUND_FLOOR_M + FLOOR_M + PARAPET_M,
                0.0,
                [block.roll(salt + 1) as f32, BUILDING, paint, mark],
            );
        }

        let anchor = block.lot([0.64, 0.9], [0.22, 0.82]);
        let mark = self.let_if(block.dice(8) & 1 == 0, Kind::Anchor, door, tier);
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
        self.prop(&mast.at(0.0, 0.0, 0.3, 0.3), 11.0, 0.0, STEEL);
        self.prop(&mast.at(0.0, 0.0, 2.4, 0.4), 2.6, 11.0, TANK);
        self.prop(&mast.at(0.0, 0.0, 2.2, 0.12), 0.18, 13.6, LAMP);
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
    pub(super) fn build_parade(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, YARD, 0.0, 0.0]);
        let paint = (block.dice(6) % 8) as f32;
        for unit in 0..5_u32 {
            let salt = 100 + unit * 8;
            let lot = block.lot([f64::from(unit) / 5.0, f64::from(unit + 1) / 5.0], [0.62, 0.97]);
            let shop = lot.at(0.0, 0.0, lot.half_along + GAP_M * 0.9, lot.half_across + GAP_M * 0.9);
            let mark = self.let_if(unit == 2 && block.dice(salt) & 1 == 0, Kind::MallUnit, nodes[2], tier);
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
        let mark = self.let_if(block.dice(8).is_multiple_of(4), Kind::CornerStore, nodes[0], tier);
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

    /// The works: sheds on hardstanding, tank farms, the odd chimney.
    pub(super) fn build_works(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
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

            let mark = self.let_if(
                block.dice(salt + 3).is_multiple_of(6),
                Kind::Warehouse,
                nearest(&block.corners, nodes, lot.centre),
                tier,
            );
            self.roofed(
                &lot,
                height,
                [seed, SHED, cladding, mark],
                0.3,
                1.6 + block.roll(salt + 4) * 1.6,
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

    /// A school: a long brick building, a hall, buses at the kerb, a playground, and a playing
    /// field with a running track round it.
    pub(super) fn build_school(&mut self, block: &Block) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, LAWN, 0.0, 0.0]);
        let field = block.patch([0.46, 0.96], [0.1, 0.9]);
        pave(&mut self.flats, field, [0.5, PITCH, 1.0, 0.0]);
        let yard = block.patch([0.03, 0.42], [0.6, 0.98]);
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
        self.prop(&pole, 10.0, 0.0, STEEL);
        self.prop(&pole.at(0.9, 0.0, 0.9, 0.05), 1.1, 8.8, SEATS);

        let hall = block.lot([0.24, 0.41], [0.64, 0.96]);
        self.roofed(
            &hall,
            7.0,
            [block.roll(6) as f32, SHED, BRICK, 0.0],
            0.3,
            2.6,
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

    /// City hall on its square: a stone block with two wings and a clock tower.
    pub(super) fn build_civic(&mut self, block: &Block) {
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
    pub(super) fn build_campus(&mut self, block: &Block) {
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
            self.roofed(
                &lot,
                height,
                [block.roll(salt + 1) as f32, BUILDING, BRICK, 0.0],
                0.4,
                lot.half_across * 0.6,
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
    pub(super) fn build_hospital(&mut self, block: &Block) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, PLAZA, 0.0, 0.0]);
        let wards = block.lot([0.1, 0.9], [0.36, 0.64]);
        push(&mut self.structures, &wards, 38.0, 0.0, [0.63, BUILDING, PEACH, 0.0]);
        for run in [[0.08, 0.3], [0.7, 0.92]] {
            let wing = block.lot(run, [0.06, 0.94]);
            push(&mut self.structures, &wing, 21.0, 0.0, [0.63, BUILDING, PEACH, 0.0]);
            self.clutter_roof(block, &wing, 21.0, 40);
        }
        self.prop(&wards.at(0.0, 0.0, 7.0, 7.0), 0.7, 38.0, CONCRETE);
        for corner in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
            let lamp = wards.at(corner[0] * 6.4, corner[1] * 6.4, 0.12, 0.12);
            self.prop(&lamp, 0.2, 38.7, LAMP);
        }
    }

    /// Farmland the city has not reached yet, with a barn in one field in three.
    pub(super) fn sow_fields(&mut self, block: &Block) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, LAWN, 2.0, 0.0]);
        if block.dice(5).is_multiple_of(3) {
            let barn = block.lot([0.1, 0.34], [0.1, 0.3]);
            self.roofed(
                &barn,
                6.0,
                [block.roll(6) as f32, SHED, RUST, 0.0],
                0.3,
                3.2,
                [0.4, ROOF, TIN, 0.0],
            );
        }
        self.plant_copse(block, 300, 3);
    }

    /// A stair hut, a few air-conditioning units and the occasional water tank.
    pub(super) fn clutter_roof(&mut self, block: &Block, roof: &Lot, top: f64, salt: u32) {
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

    /// A car left in a parking bay: its body and the glass above, in one of a dozen paints.
    pub(super) fn park_car(&mut self, at: Point, nose: Point, dice: u32) {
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
    pub(super) fn fill_bays(&mut self, block: &Block, from: f64, to: f64, planted: &[f64], salt: u32) {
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
}
