//! The fairground, the pier, the stadium and the bridges.

use super::*;

impl Builder {
    /// The county fair, on four blocks: the rodeo arena, the midway, the stock barns and the
    /// field where everyone parks.
    pub(super) fn hold_fair(&mut self, block: &Block, nodes: [u16; 4], tier: Tier, quarter: u32) {
        if quarter == 3 {
            pave(&mut self.flats, block.ground(), [block.roll(4) as f32, YARD, 0.0, 0.0]);
            // The gate: two posts and a banner between them.
            let gate = block.lot([0.4, 0.6], [0.0, 0.06]);
            let posts = [-1.0, 1.0].map(|post| gate.at(post * 6.0, 0.0, 0.4, 0.4));
            self.raise_gate(posts, 7.5, false, &gate.at(0.0, 0.0, 6.4, 0.25), [1.6, 5.9]);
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
                    self.roofed(
                        &lot,
                        5.5,
                        [block.roll(20 + barn) as f32, SHED, RUST, 0.0],
                        0.3,
                        3.0,
                        [0.4, ROOF, TIN, 0.0],
                    );
                }
                let ring = block.patch([0.3, 0.7], [0.68, 0.94]);
                pave(&mut self.flats, ring, [0.5, ARENA, 0.0, 0.0]);
            }
        }
    }

    /// The rodeo arena: raked dirt inside a rail, bucking chutes at one end, bleachers down both
    /// sides, an announcer's box and floodlights.
    pub(super) fn build_rodeo(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        let arena = block.patch([0.16, 0.84], [0.3, 0.7]);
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
                self.prop(&bench, 1.1 * f64::from(step + 1), 0.0, paint);
            }
            // A tin roof over the back rows.
            let back = block.lot(
                [0.2, 0.8],
                [
                    (near + side * 0.12).min(near + side * 0.21),
                    (near + side * 0.12).max(near + side * 0.21),
                ],
            );
            self.prop(
                &back.at(0.0, 0.0, back.half_along + 3.0, back.half_across + 3.0),
                0.4,
                9.0,
                TIN,
            );
            for post in [-1.0, 0.0, 1.0] {
                let leg = back.at(post * back.half_along, side * back.half_across, 0.2, 0.2);
                self.prop(&leg, 9.0, 0.0, STEEL);
            }
        }

        // Chutes at the west end, with the announcer's box over them.
        let chutes = block.lot([0.08, 0.15], [0.34, 0.66]);
        for chute in 0..6 {
            let across_m = (f64::from(chute) - 2.5) * chutes.half_across / 3.0;
            self.prop(
                &chutes.at(0.0, across_m, chutes.half_along + 2.0, 0.12),
                1.9,
                0.0,
                STEEL,
            );
        }
        let booth = chutes.at(0.0, 0.0, 2.6, 4.5);
        let mark = self.let_out(Kind::Concession, nearest(&block.corners, nodes, booth.centre), tier);
        push(&mut self.structures, &booth, 3.2, 4.2, [0.7, BUILDING, LEMON, mark]);
        for leg in [-1.0, 1.0] {
            self.prop(&booth.at(0.0, leg * 4.0, 0.25, 0.25), 4.2, 0.0, STEEL);
        }

        for (s, t) in [(0.14, 0.24), (0.86, 0.24), (0.14, 0.76), (0.86, 0.76)] {
            self.stand_light(block.within(s, t), [1.0, 0.0], 20.0, 0.3, [1.6, 0.4, 1.2]);
        }
    }

    /// The midway: a big wheel, a big top, a carousel, and two rows of stalls to let, under
    /// strings of lights.
    pub(super) fn pitch_midway(&mut self, block: &Block, nodes: [u16; 4], tier: Tier) {
        let ground = block.lot([0.0, 1.0], [0.0, 1.0]);

        // The wheel stands in the plane of the block's long axis.
        let wheel = ground.at(-ground.half_along * 0.48, -ground.half_across * 0.42, 0.0, 0.0);
        self.raise_wheel(&wheel, 15.0, 17.5);
        let tent = ground.at(ground.half_along * 0.42, -ground.half_across * 0.45, 11.0, 8.0);
        self.pitch_tent(&tent, 0.0, 4.0, 0.6, 7.0);
        self.spin_carousel(&ground.at(0.0, ground.half_across * 0.08, 4.5, 4.5), 0.0, 2.4);

        // Stalls down both sides of the midway, every other one to let.
        for (row, across) in [0.5, 0.86].into_iter().enumerate() {
            for stall in 0..7_u32 {
                let along_m = (f64::from(stall) - 3.0) * ground.half_along * 0.26;
                let booth = ground.at(along_m, (across - 0.5) * 2.0 * ground.half_across, 3.4, 2.4);
                let mark = self.let_if(
                    (stall + row as u32).is_multiple_of(2),
                    Kind::Concession,
                    nearest(&block.corners, nodes, booth.centre),
                    tier,
                );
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
            let foot = ground.at(along_m, 0.36 * ground.half_across, 0.0, 0.0).centre;
            self.stand_light(foot, ground.along, 5.0, 0.1, [0.18, 0.18, 0.25]);
        }
    }

    /// Two posts with a banner between them, and a lamp on each post of a gate that is lit.
    /// `hung` is how tall the banner is and how far off the ground.
    pub(super) fn raise_gate(&mut self, posts: [Lot; 2], height: f64, lit: bool, banner: &Lot, hung: [f64; 2]) {
        for post in &posts {
            self.prop(post, height, 0.0, SEATS);
            if lit {
                self.prop(&post.at(0.0, 0.0, 0.5, 0.5), 0.5, height, LAMP);
            }
        }
        self.prop(banner, hung[0], hung[1], LEMON);
    }

    /// A big wheel turning in the plane of `wheel`'s long axis, about a hub so far off the ground:
    /// a lit rim, gondolas on spokes, and the legs it stands on. The rim and spokes are short
    /// lengths, each as wide and as tall as its slope needs.
    pub(super) fn raise_wheel(&mut self, wheel: &Lot, radius: f64, hub: f64) {
        const RIM_LENGTHS: u32 = 48;
        const SPOKE_LENGTHS: u32 = 8;
        let length_m = std::f64::consts::TAU * radius / f64::from(RIM_LENGTHS);
        for part in 0..RIM_LENGTHS {
            let turn = f64::from(part) / f64::from(RIM_LENGTHS) * std::f64::consts::TAU;
            let (out, up) = (turn.sin() * radius, hub + turn.cos() * radius);
            let tall = 0.5 + turn.sin().abs() * length_m;
            self.prop(
                &wheel.at(out, 0.0, 0.25 + turn.cos().abs() * length_m / 2.0, 0.3),
                tall,
                up - tall / 2.0,
                STEEL,
            );
            for face in [-1.0, 1.0] {
                self.prop(&wheel.at(out, face * 0.4, 0.2, 0.12), 0.4, up - 0.2, LAMP);
            }
            if part % 4 == 0 {
                let paint = [LEMON, SEATS, AQUA, LILAC][(part / 4 % 4) as usize];
                self.prop(&wheel.at(out, 0.0, 1.0, 0.9), 1.5, up - 2.3, paint);
                for length in 0..SPOKE_LENGTHS {
                    let part_out = (f64::from(length) + 0.5) / f64::from(SPOKE_LENGTHS);
                    let tall = 0.22 + turn.cos().abs() * radius / f64::from(SPOKE_LENGTHS);
                    self.prop(
                        &wheel.at(
                            out * part_out,
                            0.0,
                            0.11 + turn.sin().abs() * radius / f64::from(SPOKE_LENGTHS * 2),
                            0.1,
                        ),
                        tall,
                        hub + turn.cos() * radius * part_out - tall / 2.0,
                        STEEL,
                    );
                }
            }
        }
        for side in [-1.0, 1.0] {
            for step in 0..6 {
                let lean = radius * 0.35 * (1.0 - f64::from(step) / 6.0);
                for foot in [-1.0, 1.0] {
                    self.prop(
                        &wheel.at(foot * lean, side * 1.2, 0.32, 0.22),
                        hub / 6.0,
                        hub / 6.0 * f64::from(step),
                        STEEL,
                    );
                }
            }
        }
        self.prop(&wheel.at(0.0, 0.0, 0.7, 1.4), 1.4, hub - 0.7, LAMP);
    }

    /// A big top: striped canvas walls under a peaked roof, which is the one structure and
    /// overhangs them, and a pennant on a pole.
    pub(super) fn pitch_tent(&mut self, tent: &Lot, base: f64, walls: f64, overhang: f64, rise: f64) {
        self.prop(tent, walls, base, SEATS);
        push(
            &mut self.structures,
            &tent.at(0.0, 0.0, tent.half_along + overhang, tent.half_across + overhang),
            rise,
            base + walls,
            [0.4, ROOF, CREAM, 0.0],
        );
        let pole = base + walls + rise - 0.5;
        self.prop(&tent.at(0.0, 0.0, 0.12, 0.12), 3.0, pole, STEEL);
        self.prop(&tent.at(0.8, 0.0, 0.8, 0.05), 0.9, pole + 1.9, LEMON);
    }

    /// A carousel: a deck, a column, eight horses, and a roof with a light on top. The roof is
    /// the one structure.
    pub(super) fn spin_carousel(&mut self, carousel: &Lot, base: f64, rise: f64) {
        self.prop(carousel, 0.5, base, LEMON);
        self.prop(&carousel.at(0.0, 0.0, 0.5, 0.5), 3.4, 0.5, SEATS);
        push(
            &mut self.structures,
            &carousel.at(0.0, 0.0, carousel.half_along + 0.5, carousel.half_across + 0.5),
            rise,
            3.6,
            [0.4, ROOF, SEATS, 0.0],
        );
        self.prop(&carousel.at(0.0, 0.0, 0.3, 0.3), 0.5, 3.6 + rise, LAMP);
        let ring = carousel.half_along - 1.1;
        for horse in 0..8_u32 {
            let turn = f64::from(horse) / 8.0 * std::f64::consts::TAU;
            self.prop(
                &carousel.at(turn.cos() * ring, turn.sin() * ring, 0.5, 0.25),
                1.1,
                1.0,
                [CREAM, AQUA, LILAC, ROSE][(horse % 4) as usize],
            );
        }
    }

    /// The carnival pier: a timber deck on piles out from the north bank, widening to a head
    /// that carries a big wheel, a carousel, a helter-skelter and a drop tower. `shore` is where
    /// it leaves the bank, pointing across the river, and `reach` how far out it goes.
    pub(super) fn build_pier(&mut self, shore: &Lot, reach: f64) {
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
                self.prop(&under, RIVER_DROP_M, -RIVER_DROP_M - 0.3, BARK);
            }
        }
        for along_m in [2.0, neck - 2.0] {
            for side in [-1.0, 1.0] {
                let under = shore.at(along_m, side * (STEM_HALF_M - 1.4), 0.45, 0.45);
                self.prop(&under, RIVER_DROP_M, -RIVER_DROP_M - 0.3, BARK);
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
            self.prop(rail, 0.12, 1.0, CREAM);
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
        let posts = [-1.0, 1.0].map(|side| shore.at(0.6, side * 5.2, 0.4, 0.4));
        self.raise_gate(posts, 6.4, true, &shore.at(0.6, 0.0, 0.22, 5.6), [1.5, 4.7]);
        // Stalls under awnings down both sides of the stem.
        for (stall, along_m) in [4.5, 10.0, 15.5].into_iter().enumerate() {
            if along_m + 3.0 > neck {
                continue;
            }
            for (row, side) in [-1.0, 1.0].into_iter().enumerate() {
                let booth = shore.at(along_m, side * (STEM_HALF_M - 2.6), 2.0, 1.7);
                let paint = [ROSE, AQUA, LEMON, LILAC][(stall * 2 + row) % 4];
                push(&mut self.structures, &booth, 2.6, 0.08, [0.3, PROP, paint, 0.0]);
                let canvas = if (stall + row) % 2 == 0 { SEATS } else { CREAM };
                push(
                    &mut self.structures,
                    &booth.at(0.0, 0.0, 2.5, 2.2),
                    1.3,
                    2.68,
                    [0.4, ROOF, canvas, 0.0],
                );
            }
        }

        // The big wheel stands along the pier, so that it faces up and down the river, with a
        // big top between it and the carousel.
        self.raise_wheel(&head.at(0.0, 14.0, 0.0, 0.0), 16.0, 18.8);
        self.pitch_tent(&head.at(-5.0, 1.5, 6.5, 5.0), 0.08, 3.4, 0.5, 5.2);
        self.spin_carousel(&head.at(-5.5, -15.0, 4.2, 4.2), 0.08, 2.3);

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
            let ring = Lot::square(tower.centre, if hoop % 2 == 0 { shore.along } else { turned }, girth);
            self.prop(
                &ring,
                2.0,
                0.08 + 2.0 * f64::from(hoop),
                if hoop % 2 == 0 { SEATS } else { CREAM },
            );
        }
        push(
            &mut self.structures,
            &tower.at(0.0, 0.0, 2.3, 2.3),
            2.6,
            14.08,
            [0.4, ROOF, LEMON, 0.0],
        );
        self.prop(&tower.at(0.0, 0.0, 0.3, 0.3), 0.6, 16.7, LAMP);

        // The drop tower, at the very end: a mast, the ring of seats part way up it, and a light.
        let mast = head.at(HEAD_M / 2.0 - 3.0, -5.0, 0.0, 0.0);
        self.prop(&mast.at(0.0, 0.0, 0.5, 0.5), 27.0, 0.08, STEEL);
        self.prop(&mast.at(0.0, 0.0, 1.9, 1.9), 1.3, 16.5, AQUA);
        self.prop(&mast.at(0.0, 0.0, 1.0, 1.0), 0.5, 2.0, LEMON);
        self.prop(&mast.at(0.0, 0.0, 0.75, 0.75), 0.8, 27.08, LAMP);
    }

    /// A bowl of stands around a pitch, open at the gate, with floodlights and kiosks to let.
    pub(super) fn raise_stadium(&mut self, block: &Block, gate: u16, density: f64) {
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
        let tier = if density > 0.15 {
            Tier::MainStreet
        } else {
            Tier::SideStreet
        };

        let edge = SETBACK_M / (ground.half_along * 2.0);
        pave(
            &mut self.flats,
            block.patch([edge, 1.0 - edge], [edge, 1.0 - edge]),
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

    /// A bridge from the north bank to the south. `midstream` is how far along it from its middle
    /// the middle of the river lies, and `water` is half the river's width there.
    pub(super) fn span_bridge(&mut self, from: Point, to: Point, half_width: f64, midstream: f64, water: f64) {
        let span = distance(from, to);
        let deck = Lot {
            centre: midpoint(from, to),
            along: heading(from, to),
            half_along: span / 2.0 - half_width - 0.5,
            half_across: half_width,
        };
        // The deck is a slab from wall to wall under the roadway, on piers with pointed noses
        // that stand a little proud of it upstream and down.
        self.prop(
            &deck.at(midstream, 0.0, water + 1.2, half_width + 1.1),
            1.1,
            -1.15,
            CONCRETE,
        );
        let piers = ((water * 2.0 / 26.0).round() as u32).max(1);
        for pier in 1..=piers {
            let along_m = midstream - water + water * 2.0 * f64::from(pier) / f64::from(piers + 1);
            self.prop(
                &deck.at(along_m, 0.0, 1.1, half_width + 0.4),
                RIVER_DROP_M - 0.9,
                -RIVER_DROP_M - 0.3,
                CONCRETE,
            );
            for nose in [1.0, 0.55] {
                self.prop(
                    &deck.at(along_m, 0.0, 1.1 * nose, half_width + 0.4 + 2.4 * (1.6 - nose)),
                    RIVER_DROP_M - 1.6,
                    -RIVER_DROP_M - 0.3,
                    CONCRETE,
                );
            }
        }
        for side in [-1.0, 1.0] {
            let edge = side * (half_width + 0.45);
            self.prop(&deck.at(0.0, edge, deck.half_along, 0.4), 1.25, 0.0, CONCRETE);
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
                self.prop(
                    &deck.at(middle, edge, length_m / 2.0, 0.35),
                    (far - near).abs() + 0.8,
                    near.min(far),
                    TERRACOTTA,
                );
                if length > 0 && length % 2 == 0 {
                    let hanger = deck.at(middle - length_m / 2.0, edge, 0.1, 0.1);
                    self.prop(&hanger, near, 0.0, STEEL);
                }
            }
            for run in [-1.0, 1.0] {
                let foot = deck.at(run * deck.half_along, edge, 0.0, 0.0).centre;
                self.stand_light(foot, deck.along, 7.5, 0.32, [0.4, 0.4, 0.5]);
            }
        }
    }
}
