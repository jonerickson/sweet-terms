import { FLOATS_PER_BOX } from '../net/worldFiles';
import {
    CABIN,
    CREAM,
    FLOATS_PER_GLOW,
    HULL,
    LAMP,
    type Moving,
    PORT,
    PROP,
    type Pose,
    RUST,
    SAIL,
    STARBOARD,
    STEEL,
    WASH,
    boxWriter,
    mulberry,
} from './boxes';
import type { CityGeometry } from './cityGeometry';

/** Where a hull's foot is: a little under the water, which lies `RIVER_DROP_M` below the street. */
const WATERLINE_M = -3.55;
/** A bridge's piers stand about this far apart: `span_bridge` in the simulation's skyline. */
const PIER_SPACING_M = 26;
/** Boats begin to line up for a gap between piers this far from a bridge, and are lined up by this far. */
const APPROACH_M = [85, 26];
/**
 * The carnival pier stands this far downstream of the highway's bridge, off the north bank, and boats
 * keep to these lanes to pass its head: `PIER_DOWNSTREAM_M` and `PIER_REACH` in the skyline.
 */
const PIER_DOWNSTREAM_M = 120;
const PAST_THE_PIER = [0.42, 0.72];
const HIGHWAY = 3;
const MOST_BOXES_PER_BOAT = 10;

const LAUNCH = 0;
const TOUR_BOAT = 1;
const BARGE = 2;
const YACHT = 3;
/** Half the length and half the beam of each, for the wash it leaves. */
const HALVES_M = [
    [4.1, 1.4],
    [9.5, 2.7],
    [13, 3.3],
    [4.2, 1.4],
];
const KNOTS_M_PER_S = [6.5, 4, 2.8, 3.4];
/** Hull paints from the buildings' palette, and cabin paints from `coachwork`. */
const HULLS = [0, 4, 11, 5, 0, 13];
const SALOONS = [4, 6, 5, 9];
const CARGOES = [10, 11, 3, 13, 9, 14];

interface Boat {
    kind: number;
    paint: number;
    trim: number;
    /** Where it is at a moment: metres east along the river, and how far across, from -1 on the north bank to 1 on the south. */
    east(seconds: number): number;
    across(seconds: number): number;
    /** How fast it is going, as a share of full ahead. */
    way: number;
}

/** Something boats must steer for: where it stands along the river, and the lanes that are open past it. */
interface Crossing {
    x: number;
    gaps: number[];
}

/**
 * What sails on the river: launches, tour boats and barges that keep to the right and go under the
 * bridges between their piers, yachts that tack back and forth where there is no bridge to stop a
 * mast, and a few boats tied up along the embankment. Like the traffic, it is scenery made in the browser.
 */
export function createFleet(geometry: CityGeometry, seed = 1) {
    const random = mulberry(seed);
    const pick = <T>(from: readonly T[]) => from[Math.floor(random() * from.length)];
    const river = geometry.river;
    const reaches = river.length / 3;
    const west = river[0] ?? 0;
    const step = reaches > 1 ? river[3] - river[0] : 1;
    const length = step * Math.max(reaches - 1, 1);

    const reachAt = (x: number) => Math.min(Math.max((x - west) / step, 0), reaches - 1.001);
    const midstreamOf = (reach: number) => river[Math.min(Math.max(reach, 0), reaches - 1) * 3 + 1];
    /** The middle of the river, `x` metres east of the middle of the city. */
    const midstream = (x: number) => {
        const along = reachAt(x);
        const index = Math.floor(along);
        return smooth(
            midstreamOf(index - 1),
            midstreamOf(index),
            midstreamOf(index + 1),
            midstreamOf(index + 2),
            along - index,
        );
    };
    /** Half the river's width there. */
    const halfWidth = (x: number) => {
        const along = reachAt(x);
        const index = Math.floor(along);
        return river[index * 3 + 2] + (river[index * 3 + 5] - river[index * 3 + 2]) * (along - index);
    };

    // Every bridge, by where it crosses, with the middle of each gap between its piers.
    const bridges: Crossing[] = [];
    // And whatever else stands in the water, with the lanes left open beside it.
    const obstacles: Crossing[] = [];
    if (reaches >= 4) {
        const side = (node: number) => geometry.nodes[node * 2 + 1] > midstream(geometry.nodes[node * 2]);
        for (let street = 0; street < geometry.streets.length / 4; street++) {
            const [from, to] = [geometry.edges[street * 4] & 0xffff, geometry.edges[street * 4] >>> 16];
            if (side(from) === side(to)) {
                continue;
            }
            const [north, south] = side(to) ? [from, to] : [to, from];
            const [nx, nz, sx, sz] = [
                ...geometry.nodes.subarray(north * 2, north * 2 + 2),
                ...geometry.nodes.subarray(south * 2, south * 2 + 2),
            ];
            const run = Math.hypot(sx - nx, sz - nz);
            const middle = [(nx + sx) / 2, (nz + sz) / 2];
            const water = halfWidth(middle[0]);
            const slope = (midstream(middle[0] + 1) - midstream(middle[0] - 1)) / 2;
            const offset = (midstream(middle[0]) - middle[1]) / Math.hypot(1, slope);
            const piers = Math.max(1, Math.round((water * 2) / PIER_SPACING_M));
            const gaps = Array.from({ length: piers + 1 }, (_, gap) => {
                const along = offset - water + (water * 2 * (gap + 0.5)) / (piers + 1);
                const [x, z] = [middle[0] + ((sx - nx) / run) * along, middle[1] + ((sz - nz) / run) * along];
                return (z - midstream(x)) / halfWidth(x);
            });
            bridges.push({ x: middle[0], gaps });
            if (geometry.roads[street * 4] === HIGHWAY) {
                obstacles.push({ x: middle[0] + PIER_DOWNSTREAM_M, gaps: PAST_THE_PIER });
            }
        }
        bridges.sort((a, b) => a.x - b.x);
    }
    /** Everything a boat has to line up for. */
    const crossings = [...bridges, ...obstacles];

    /** How far across the river a boat that keeps `lane` across it is at `x`, once it has lined up for any bridge. */
    const steer = (x: number, lane: number) => {
        let across = lane;
        let most = 0;
        for (const crossing of crossings) {
            const away = Math.abs(x - crossing.x);
            if (away < APPROACH_M[0]) {
                let gap = crossing.gaps[0];
                for (const each of crossing.gaps) {
                    gap = Math.abs(each - lane) < Math.abs(gap - lane) ? each : gap;
                }
                const part = Math.min(Math.max((APPROACH_M[0] - away) / (APPROACH_M[0] - APPROACH_M[1]), 0), 1);
                const lined = part * part * (3 - 2 * part);
                if (lined >= most) {
                    most = lined;
                    across = lane + (gap - lane) * lined;
                }
            }
        }
        return across;
    };
    /** How far south of the middle of the city a boat keeping `lane` is at `x`. */
    const southing = (x: number, lane: number) => midstream(x) + steer(x, lane) * halfWidth(x);

    const boats: Boat[] = [];
    if (reaches >= 4) {
        // Through traffic, east on the south side and west on the north, round and round: the
        // river runs on past the edge of the board, which is where they turn about unseen.
        const through = [
            LAUNCH,
            TOUR_BOAT,
            LAUNCH,
            BARGE,
            LAUNCH,
            TOUR_BOAT,
            BARGE,
            LAUNCH,
            LAUNCH,
            TOUR_BOAT,
            BARGE,
            LAUNCH,
        ];
        through.forEach((kind, index) => {
            const heading = index % 2 === 0 ? 1 : -1;
            const lane = heading * [0.62, 0.42, 0.24, 0.5][kind];
            const start = ((index + random() * 0.7) / through.length) * length;
            const knots = KNOTS_M_PER_S[kind] * (0.85 + 0.3 * random());
            boats.push({
                kind,
                paint: kind === BARGE ? RUST : pick(HULLS),
                trim: kind === BARGE ? pick(CARGOES) : pick(SALOONS),
                east: (seconds) => west + ((((start + heading * knots * seconds) % length) + length) % length),
                across: () => lane,
                way: 1,
            });
        });

        // Yachts keep to the open water between two bridges, beating up one side and running down the other.
        const stops = [west, ...crossings.map((crossing) => crossing.x).sort((a, b) => a - b), west + length];
        const open = stops
            .slice(1)
            .map((stop, index) => [stops[index], stop])
            .filter(([from, to]) => to - from > 260)
            .sort((a, b) => b[1] - b[0] - (a[1] - a[0]))
            .slice(0, 4);
        for (const [from, to] of open) {
            const reach = Math.min(120, (to - from) / 2 - 70);
            const middle = (from + to) / 2 + (random() - 0.5) * ((to - from) / 2 - 70 - reach);
            const turn = KNOTS_M_PER_S[YACHT] / reach;
            const begun = random() * 6.2832;
            boats.push({
                kind: YACHT,
                paint: pick(HULLS),
                trim: 0,
                east: (seconds) => middle + reach * Math.sin(seconds * turn + begun),
                across: (seconds) => 0.5 * Math.cos(seconds * turn + begun),
                way: 0.7,
            });
        }

        // Launches and yachts tied up along the walls, away from the bridges.
        for (let berth = 0; berth < 9; berth++) {
            const x = west + 170 + random() * (length - 340);
            if (crossings.some((crossing) => Math.abs(crossing.x - x) < 60)) {
                continue;
            }
            const bank = berth % 2 === 0 ? 1 : -1;
            const lane = bank * (1 - 3.2 / halfWidth(x));
            const kind = berth % 3 === 2 ? TOUR_BOAT : LAUNCH;
            boats.push({
                kind,
                paint: pick(HULLS),
                trim: pick(SALOONS),
                east: () => x,
                across: () => lane,
                way: 0,
            });
        }
    }

    const boxes = new Float32Array(boats.length * MOST_BOXES_PER_BOAT * FLOATS_PER_BOX);
    const glows = new Float32Array(boats.length * FLOATS_PER_GLOW);
    const writer = boxWriter(boxes);
    const pose: Pose = { x: 0, z: 0, ahead: [1, 0], base: WATERLINE_M };
    /** The first of each boat's boxes, as of the last `sail`. */
    const firstBox = new Uint16Array(boats.length);

    const lights = (forward: number, out: number, up: number, stern: number, sternUp: number) => {
        writer.put(pose, forward, -out, up, 0.2, 0.2, 0.2, PROP, PORT);
        writer.put(pose, forward, out, up, 0.2, 0.2, 0.2, PROP, STARBOARD);
        writer.put(pose, stern, 0, sternUp, 0.18, 0.18, 0.18, PROP, LAMP);
    };
    const build = (boat: Boat) => {
        switch (boat.kind) {
            case LAUNCH:
                writer.put(pose, -1.3, 0, 0, 5.4, 2.5, 1.0, HULL, boat.paint);
                writer.put(pose, 2.8, 0, 0, 2.8, 2.5, 1.0, HULL, boat.paint, 1);
                writer.put(pose, -0.5, 0, 1.0, 2.7, 1.9, 0.9, CABIN, CREAM);
                lights(0.2, 0.8, 1.9, -3.8, 1.0);
                break;
            case TOUR_BOAT:
                writer.put(pose, -1.5, 0, 0, 15, 5, 1.0, HULL, boat.paint);
                writer.put(pose, 8, 0, 0, 4, 5, 1.0, HULL, boat.paint, 1);
                // A glazed saloon, lit after dark, under a string of lamps.
                writer.put(pose, -1.5, 0, 1.0, 12.5, 4.3, 1.1, CABIN, boat.trim, 1);
                writer.put(pose, -1.5, 0, 2.1, 11, 0.14, 0.1, PROP, LAMP);
                lights(6.6, 1.9, 1.0, -8.8, 1.0);
                break;
            case BARGE:
                writer.put(pose, -2, 0, 0, 22, 6.2, 1.15, HULL, boat.paint);
                writer.put(pose, 11, 0, 0, 4, 6.2, 1.15, HULL, boat.paint, 1);
                for (let hold = 0; hold < 3; hold++) {
                    writer.put(pose, 5.6 - hold * 5.6, 0, 1.15, 4.8, 4.8, 0.85, PROP, (boat.trim + hold * 5) % 16);
                }
                writer.put(pose, -10.6, 0, 1.15, 3.2, 4.6, 1.05, CABIN, CREAM, 1);
                lights(9.4, 2.4, 1.15, -12.8, 1.15);
                break;
            default:
                writer.put(pose, -1.2, 0, 0, 5.6, 2.5, 0.9, HULL, boat.paint);
                writer.put(pose, 3, 0, 0, 2.8, 2.5, 0.9, HULL, boat.paint, 1);
                writer.put(pose, -0.9, 0, 0.9, 2.6, 1.5, 0.5, CABIN, CREAM);
                // Mast and boom, the mainsail abaft the mast and the jib before it, both with their heads at the masthead.
                writer.put(pose, 0.9, 0, 0.9, 0.14, 0.14, 11, PROP, STEEL);
                writer.put(pose, -1.0, 0, 2.0, 3.8, 0.1, 0.1, PROP, STEEL);
                writer.put(pose, -0.95, 0, 2.1, 3.7, 0.06, 9.3, SAIL, CREAM);
                writer.put(pose, 2.5, 0, 1.3, 3.2, 0.06, 8.8, SAIL, CREAM, 0, -1);
                lights(3.4, 0.55, 0.9, 0.9, 11.9);
        }
    };

    return {
        boats: boats.length,
        moving: { boxes, count: 0, glows, glowCount: 0 } as Moving,

        /** Put every boat where it is `seconds` into the day. */
        sail(seconds: number) {
            writer.seek(0);
            let washes = 0;
            for (let index = 0; index < boats.length; index++) {
                const boat = boats[index];
                const x = boat.east(seconds);
                const lane = boat.across(seconds);
                // A boat going nowhere lies along the wall.
                const nextX = boat.way > 0 ? boat.east(seconds + 0.5) : x + 1;
                const nextLane = boat.way > 0 ? boat.across(seconds + 0.5) : lane;
                pose.x = x;
                pose.z = southing(x, lane);
                const nextZ = southing(nextX, nextLane);
                const run = Math.hypot(nextX - x, nextZ - pose.z) || 1;
                pose.ahead[0] = (nextX - x) / run;
                pose.ahead[1] = (nextZ - pose.z) / run;
                pose.base = WATERLINE_M + 0.05 * Math.sin(seconds * 1.1 + index * 2.4);
                firstBox[index] = writer.count;
                build(boat);

                if (boat.way > 0) {
                    const wash = washes++ * FLOATS_PER_GLOW;
                    glows[wash] = pose.x;
                    glows[wash + 1] = pose.z;
                    glows[wash + 2] = pose.ahead[0];
                    glows[wash + 3] = pose.ahead[1];
                    glows[wash + 4] = HALVES_M[boat.kind][0];
                    glows[wash + 5] = HALVES_M[boat.kind][1];
                    glows[wash + 6] = WASH;
                    glows[wash + 7] = boat.way;
                }
            }
            this.moving.count = writer.count;
            this.moving.glowCount = washes;
        },

        /** Where a boat was last put, and how far across the river that is: -1 at the north bank and 1 at the south. For tests. */
        berth(boat: number) {
            const [x, z] = boxes.subarray(firstBox[boat] * FLOATS_PER_BOX);
            return {
                x,
                z,
                across: (z - midstream(x)) / halfWidth(x),
                kind: boats[boat].kind,
                under: bridges.some((bridge) => Math.abs(bridge.x - x) < 8),
            };
        },
        /** Where the bridges cross, in metres east of the middle of the city. */
        bridges: bridges.map((bridge) => bridge.x),
    };
}

/** A smooth curve through four evenly spaced values, between the second and the third: `curve` in the simulation's city. */
function smooth(a: number, b: number, c: number, d: number, part: number): number {
    return (
        0.5 *
        (2 * b +
            (c - a) * part +
            (2 * a - 5 * b + 4 * c - d) * part * part +
            (3 * b - a - 3 * c + d) * part * part * part)
    );
}
