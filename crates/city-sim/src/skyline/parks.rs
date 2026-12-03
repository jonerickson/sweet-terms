//! Trees, parks and what stands in them.

use super::*;

impl Builder {
    /// A trunk under a crown: mostly broadleaves, with firs in stands of their own and here and
    /// there a tree in blossom or turned gold.
    pub(super) fn plant_tree(&mut self, spot: Point, along: Point, girth: f64, height: f64, seed: f64) {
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
    pub(super) fn plant(&mut self, spot: Point, along: Point, girth: f64, height: f64, seed: f64, species: f32) {
        // How far the crown spreads for its girth, where it starts and how tall it stands, as
        // shares of the tree's height; then how much of the height is bare trunk.
        let (spread, foot, tall, bole) = match species {
            CONIFER => (0.95, 0.1, 1.15, 0.25),
            GOLDEN => (0.95, 0.2, 0.95, 0.4),
            _ => (1.25, 0.24, 0.8, 0.45),
        };
        let stem = |half: f64| Lot::square(spot, along, half);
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

    /// A lawn under trees. On the river it has a café to let.
    pub(super) fn plant_park(&mut self, block: &Block, nodes: [u16; 4], tier: Tier, riverside: bool) {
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
                [block.roll(5) as f32, BUILDING, CREAM, mark],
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

    /// A handful more trees, scattered over the whole block.
    pub(super) fn plant_copse(&mut self, block: &Block, salt: u32, trees: u32) {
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

    /// Swings, a slide and a climbing frame, in bright paint.
    pub(super) fn furnish_playground(&mut self, lot: &Lot) {
        for (toy, paint) in [LEMON, SEATS, AQUA].into_iter().enumerate() {
            let along_m = (toy as f64 - 1.0) * lot.half_along * 0.6;
            let frame = lot.at(along_m, 0.0, 1.6, 0.12);
            self.prop(&frame, 0.14, 2.3, paint);
            for leg in [-1.0, 1.0] {
                self.prop(&frame.at(leg * 1.5, 0.0, 0.1, 0.5), 2.3, 0.0, paint);
            }
            self.prop(&frame.at(0.0, 0.9, 0.5, 0.9), 0.9, 0.0, paint);
        }
    }

    /// The common: a big park on four blocks, with a wood and a bandstand, playing fields, a
    /// café and playground, and a formal garden round a fountain.
    pub(super) fn lay_common(&mut self, block: &Block, nodes: [u16; 4], tier: Tier, quarter: u32) {
        pave(&mut self.flats, block.ground(), [block.roll(4) as f32, LAWN, 0.0, 0.0]);
        let lawn = block.lot([0.0, 1.0], [0.0, 1.0]);
        match quarter {
            0 => {
                let posts = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]].map(|[x, z]| [x * 3.5, z * 3.5]);
                self.build_bandstand(&lawn.at(0.0, 0.0, 4.0, 4.0), 0.9, &posts, [0.15, 3.2], [4.6, 2.2]);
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
                    let pitch = block.patch([0.1, 0.9], [first, last]);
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
                    [block.roll(5) as f32, BUILDING, CREAM, mark],
                );
                self.furnish_playground(&lawn.at(lawn.half_along * 0.4, 0.0, 12.0, 4.0));
                self.plant_copse(block, 300, 14);
            }
            _ => {
                let square = block.patch([0.3, 0.7], [0.3, 0.7]);
                pave(&mut self.flats, square, [0.5, PLAZA, 0.0, 0.0]);
                self.build_fountain(&lawn, 3.6, 3.0, [0.5, 2.4]);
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

    /// A park in a corner between the river and two streets: a fountain in a paved round with a
    /// walk to it from each side, a bandstand, a playground and a pitch for food vans in the
    /// three corners, blossom round the fountain and shade trees along the streets. `corners`
    /// are the two ends of its river side and then the corner behind them.
    pub(super) fn lay_riverside_park(&mut self, corners: [Point; 3], seed: u32) {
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
        let river = heading(a, b);
        let paved = (inradius - 4.0).min(6.2);
        let round = Lot::square(middle, river, paved);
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
        self.prop(&round, 0.07, 0.0, CONCRETE);
        let gates = [midpoint(a, b), midpoint(b, c), midpoint(c, a)];
        for (walk, gate) in gates.into_iter().enumerate() {
            // The walks to the streets run on out to the pavement.
            let span = distance(middle, gate);
            let gate = toward(gate, span + if walk == 0 { 1.0 } else { 4.0 });
            let reach = distance(middle, gate);
            let run = heading(middle, gate);
            let flags = Lot {
                centre: midpoint(middle, gate),
                along: run,
                half_along: reach / 2.0,
                half_across: 1.5,
            };
            self.prop(&flags, 0.06, 0.0, CONCRETE);
            let side = [-run[1] * 1.5, run[0] * 1.5];
            let spot = toward(gate, span * 0.82);
            self.stand_lamp([spot[0] + side[0] * 1.6, spot[1] + side[1] * 1.6], river, 4.2);
        }

        // The fountain, with a bowl on its column.
        self.build_fountain(&round, 2.7, 2.3, [0.4, 2.5]);
        self.prop(&round.at(0.0, 0.0, 0.95, 0.95), 0.25, 2.0, CONCRETE);

        // Toward each corner, a bench on the paving and a bed of flowers behind it.
        for (bed, corner) in [a, b, c].into_iter().enumerate() {
            let out = toward(corner, 1.0);
            let facing = Lot::square(middle, [-(out[1] - middle[1]), out[0] - middle[0]], 0.0);
            self.prop(&facing.at(0.0, -(paved - 1.0), 0.95, 0.3), 0.5, 0.0, BARK);
            self.prop(
                &facing.at(0.0, -(paved + 1.5), 2.2, 0.8),
                0.4,
                0.0,
                [ROSE, LEMON, LILAC][bed],
            );
        }

        // By the bridge, a bandstand: a plinth, eight posts and a roof.
        let stand = Lot::square(toward(b, distance(middle, b) * 0.52), river, 3.3);
        let posts: [[f64; 2]; 8] = std::array::from_fn(|post| {
            let turn = post as f64 / 8.0 * std::f64::consts::TAU;
            [turn.cos() * 2.9, turn.sin() * 2.9]
        });
        self.build_bandstand(&stand, 0.8, &posts, [0.13, 3.0], [3.9, 2.1]);
        self.prop(&stand.at(0.0, 0.0, 0.25, 0.25), 0.5, 5.9, LAMP);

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
            let van_lot = Lot::square(at, kerb, 0.0);
            self.prop(&van_lot.at(0.0, 1.7, 2.1, 0.9), 0.12, 2.0, [SEATS, LEMON][van]);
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

    /// A row of small trees along each side of a block.
    pub(super) fn line_street(&mut self, block: &Block, inset: [f64; 4]) {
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

    /// A plinth, posts standing on it so many metres from its middle, and a roof, which is the
    /// one structure. `post` and `roof` are each half a width and a height.
    pub(super) fn build_bandstand(
        &mut self,
        plinth: &Lot,
        step: f64,
        posts: &[[f64; 2]],
        post: [f64; 2],
        roof: [f64; 2],
    ) {
        self.prop(plinth, step, 0.0, CONCRETE);
        for at in posts {
            self.prop(&plinth.at(at[0], at[1], post[0], post[0]), post[1], step, CREAM);
        }
        push(
            &mut self.structures,
            &plinth.at(0.0, 0.0, roof[0], roof[0]),
            roof[1],
            step + post[1],
            [0.4, ROOF, SAGE, 0.0],
        );
    }

    /// A basin so far across from its middle, the water in it, and a column: half its width and
    /// its height.
    pub(super) fn build_fountain(&mut self, at: &Lot, basin: f64, water: f64, column: [f64; 2]) {
        self.prop(&at.at(0.0, 0.0, basin, basin), 0.7, 0.0, CONCRETE);
        self.prop(&at.at(0.0, 0.0, water, water), 0.1, 0.7, AQUA);
        self.prop(&at.at(0.0, 0.0, column[0], column[0]), column[1], 0.7, CONCRETE);
    }
}
