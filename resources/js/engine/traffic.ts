import { type CityPack, FLOATS_PER_BOX, NO_EDGE } from '../net/worldFiles';
import {
    BEAM,
    BODY,
    CABIN,
    FLOATS_PER_GLOW,
    LAMP,
    type Moving,
    PROP,
    type Pose,
    SIGNAL_GREEN,
    STEEL,
    boxWriter,
    mulberry,
} from './boxes';
import { type CityGeometry, ROAD_HALF_WIDTHS_M } from './cityGeometry';

/** Lanes each way on a local street, a collector, an arterial and the highway, in metres from the middle of the road: where `shaders/city/roads.wgsl` draws them, so change the two together. */
const LANES_M = [[2.05], [1.9], [2.75, 6.25], [2.75, 6.25, 9.75]];
/** The middle of a collector's parking lane. */
const PARKING_M = 4.5;
const CRUISE_M_PER_S = [8, 10, 13, 24];
/** Metres of lane to each car at the busiest time of day. */
const HEADWAY_M = [420, 170, 150, 70];
const BAY_M = 6.4;
const BAYS_TAKEN = 0.22;
const MOST_CARS = 4500;
const BOXES_PER_CAR = 3;

/** A signal shows green to one pair of approaches for this long, then amber, then red to all for a moment before the other pair goes. */
const GREEN_S = 14;
const AMBER_S = 3;
const ALL_RED_S = 2;
const CYCLE_S = 2 * (GREEN_S + AMBER_S + ALL_RED_S);
/** From a stop line to the edge of the road it gives way to; `crossing_m` in the road shader. */
const STOP_LINE_M = 4.3;
const TURN_M_PER_S = 4.5;
/** Where side streets meet with no signal, everyone slows to this and goes when the way is clear. */
const YIELD_M_PER_S = 3;
/** A street with nothing crossing it still bends a little where it meets the next, over this far each side. */
const BEND_M = 5;
/** A car moves across the road at most this fast, and this share of its own speed: a lane takes several car lengths to change. */
const DRIFT_M_PER_S = 1.1;
const DRIFT_SHARE = 0.1;
/** Traffic that comes on or goes off at the edge of the board grows or shrinks over this far, rather than popping. */
const FADE_M = 16;
/** However tight the corner, a car comes round no faster than this, in radians a second. */
const SWING_PER_S = 2.4;

// The Intelligent Driver Model (Treiber, Hennecke and Helbing, 2000): a driver speeds up toward
// the speed they want and brakes to keep a gap that grows with speed and with closing speed.
/** Comfortable braking, in m/s². */
const BRAKING = 2.5;
/** The gap kept when standing still, bumper to bumper, in metres. */
const STANDSTILL_M = 2;
/** Each driver's own acceleration in m/s² and time kept behind the car in front in seconds: from, and how much more. */
const ACCELERATION = [1.5, 0.8];
const HEAVY_ACCELERATION = 1.0;
const TIME_GAP_S = [1.0, 0.6];
const HARDEST_BRAKING = 9;

// MOBIL (Kesting, Treiber and Helbing, 2007): change lane when it is safe for whoever would be
// behind, and when what the driver gains outweighs what that follower loses.
const POLITENESS = 0.3;
/** The gain a change must bring, in m/s², and how much less it need bring toward the kerb: slower traffic keeps right. */
const CHANGE_THRESHOLD = 0.3;
const KEEP_RIGHT_BIAS = 0.15;
/** No change may make the new follower brake harder than this. */
const SAFE_BRAKING = 3;
const SECONDS_BETWEEN_LOOKS = 1.5;

const GREEN = 0;
const AMBER = 1;
const RED = 2;

/** Cars are a little over life size, like everything that has to be seen from above the rooftops. */
const SCALE = 1.15;

const YELLOW = 8;
/** Body paints from `coachwork` in the buildings shader: white and the greys most often. */
const PAINTS = [0, 0, 0, 1, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 7, 9, 10, 11];
const LIVERIES = [4, 6, 0, 5];
/** What a lorry carries, from the buildings' palette. */
const LOADS = [0, 1, 4, 9, 10, 11, 13, 16];
/** How strongly each class of road draws a driver who could turn onto it: more of the traffic turns onto a big road than off one. */
const DRAW = [1, 1.6, 2.6, 3.5];

interface Model {
    long: number;
    wide: number;
    /** Height to the bottom of the glass. */
    body: number;
    /** The glass: metres its middle is ahead of the car's, its length and its height. */
    glass: [number, number, number];
    /** Square-cut, on big wheels: a van, a bus or a lorry. */
    boxy?: boolean;
    /** A box behind the cab: metres ahead, length and height. */
    load?: [number, number, number];
    /** A lit sign on the roof. */
    sign?: boolean;
    /** How many in a hundred vehicles are one of these. */
    share: number;
}

const MODELS: Model[] = [
    { long: 3.9, wide: 1.72, body: 0.82, glass: [-0.35, 2.3, 0.6], share: 25 },
    { long: 4.6, wide: 1.8, body: 0.8, glass: [-0.3, 2.5, 0.58], share: 29 },
    { long: 4.7, wide: 1.9, body: 1.0, glass: [-0.55, 3.0, 0.7], share: 18 },
    { long: 5.3, wide: 1.9, body: 0.95, glass: [0.45, 1.9, 0.7], share: 8 },
    { long: 5.4, wide: 2.0, body: 1.1, glass: [-0.2, 4.6, 0.95], boxy: true, share: 8 },
    { long: 4.6, wide: 1.8, body: 0.8, glass: [-0.3, 2.5, 0.58], sign: true, share: 5 },
    { long: 11, wide: 2.5, body: 1.3, glass: [0, 10.7, 1.6], boxy: true, share: 3 },
    { long: 8.6, wide: 2.4, body: 1.1, glass: [3.2, 1.9, 1.5], boxy: true, load: [-1.15, 6.1, 2.7], share: 4 },
];
const TAXI = 5;
const BUS = 6;
/** Only these are left at the kerb. */
const PARKABLE = 5;

/** How much of the traffic is out at `day`, a fraction of the day: all of it through the working day, a third of it in the small hours. */
export function busyness(day: number): number {
    const hour = (((day % 1) + 1) % 1) * 24;
    const ramp = (from: number, to: number) => Math.min(Math.max((hour - from) / (to - from), 0), 1);
    return 0.33 + 0.67 * ramp(5, 8) * (1 - ramp(18, 23));
}

export type TrafficNetwork = ReturnType<typeof trafficNetwork>;

/**
 * The streets as traffic finds them: how much of each lies between its junctions, which of them
 * lead nowhere, where traffic comes onto the board, and which junctions have signals.
 */
export function trafficNetwork(city: CityPack, geometry: CityGeometry) {
    const edgeCount = city.edges.length / 3;
    const nodeCount = city.columns * city.rows;
    const rank = (edge: number) => city.roads[edge >> 1];
    const from = (edge: number) => city.edges[edge * 3];
    const to = (edge: number) => city.edges[edge * 3 + 1];

    // Each directed street: how long it is, which way it runs, and the stretch of it that lies
    // between the junction it leaves and the junction it arrives at.
    const span = new Float32Array(edgeCount);
    const heading = new Float32Array(edgeCount * 2);
    const enters = new Float32Array(edgeCount);
    const leaves = new Float32Array(edgeCount);
    for (let edge = 0; edge < edgeCount; edge++) {
        const [a, b] = [from(edge), to(edge)];
        const [x, z] = [
            geometry.nodes[b * 2] - geometry.nodes[a * 2],
            geometry.nodes[b * 2 + 1] - geometry.nodes[a * 2 + 1],
        ];
        span[edge] = Math.hypot(x, z);
        heading.set([x / span[edge], z / span[edge]], edge * 2);

        // `geometry.roads` has the half width of the road crossed at each end of the street.
        const crossed = geometry.roads.subarray((edge >> 1) * 4 + 1, (edge >> 1) * 4 + 3);
        let [near, far] = [crossed[edge & 1], crossed[1 - (edge & 1)]].map((half) => (half > 0 ? half + 0.5 : BEND_M));
        const room = Math.max(span[edge] - 6, 0);
        if (near + far > room) {
            [near, far] = [(near * room) / (near + far), (far * room) / (near + far)];
        }
        enters[edge] = near;
        leaves[edge] = span[edge] - far;
    }

    const degree = new Uint8Array(nodeCount);
    for (let slot = 0; slot < city.outEdges.length; slot++) {
        degree[slot >> 2] += city.outEdges[slot] === NO_EDGE ? 0 : 1;
    }
    const onTheRim = (node: number) => {
        const [column, row] = [node % city.columns, Math.floor(node / city.columns)];
        return column === 0 || row === 0 || column === city.columns - 1 || row === city.rows - 1;
    };
    // Streets that run off the edge of the board are where traffic comes and goes. Any other
    // street that leads only to a dead end is somewhere nobody drives, so that nobody ever has
    // to turn round: a street is struck out when there is no way on from the end of it.
    const offTheBoard = Uint8Array.from(degree, (ways, node) => (ways === 1 && onTheRim(node) ? 1 : 0));
    const shut = new Uint8Array(edgeCount);
    for (let struck = true; struck;) {
        struck = false;
        for (let edge = 0; edge < edgeCount; edge++) {
            const node = to(edge);
            const onward = [0, 1, 2, 3].some((slot) => {
                const way = city.outEdges[node * 4 + slot];
                return way !== NO_EDGE && way !== (edge ^ 1) && !shut[way];
            });
            if (!shut[edge] && !onward && !offTheBoard[node]) {
                shut[edge] = 1;
                struck = true;
            }
        }
    }
    const gateways: number[][] = [[], [], [], []];
    for (let edge = 0; edge < edgeCount; edge++) {
        if (offTheBoard[from(edge)] && !shut[edge]) {
            gateways[rank(edge)].push(edge);
        }
    }
    // Signals stand wherever a collector or anything bigger meets another street; where only
    // side streets meet, drivers give way to one another.
    const busiest = new Uint8Array(nodeCount);
    for (let edge = 0; edge < edgeCount; edge++) {
        busiest[from(edge)] = Math.max(busiest[from(edge)], rank(edge));
    }

    return {
        edgeCount,
        nodeCount,
        span,
        /** A unit vector along each street, two floats apiece. */
        heading,
        /** How far along each street a car is clear of the junction it left, and where it comes to the next. */
        enters,
        leaves,
        /** One for each intersection where a street runs off the edge of the board. */
        offTheBoard,
        /** One for each street that leads only to a dead end. */
        shut,
        /** The streets that come onto the board, by class of road. */
        gateways,
        /** One for each intersection with signals, and for each where drivers give way instead. */
        signalled: Uint8Array.from(degree, (ways, node) => (ways >= 3 && busiest[node] >= 1 ? 1 : 0)),
        givesWay: Uint8Array.from(degree, (ways, node) => (ways >= 3 && busiest[node] === 0 ? 1 : 0)),
    };
}

/**
 * Ambient traffic: cars, vans, buses and lorries that keep to the right, follow one another, stop
 * at red lights and turn at junctions. It is scenery, made up afresh in every browser; the
 * simulation knows nothing of it. Collectors also have cars left along their kerbs.
 */
export function createTraffic(city: CityPack, geometry: CityGeometry, seed = 1) {
    const random = mulberry(seed);
    const pick = <T>(from: readonly T[]) => from[Math.floor(random() * from.length)];
    const network = trafficNetwork(city, geometry);
    const { edgeCount, span, heading, enters, leaves, gateways } = network;
    const everyGateway = gateways.flat();
    const rank = (edge: number) => city.roads[edge >> 1];
    const from = (edge: number) => city.edges[edge * 3];
    const to = (edge: number) => city.edges[edge * 3 + 1];
    const blind = (edge: number) => network.shut[edge] === 1;
    const offTheBoard = (node: number) => network.offTheBoard[node] === 1;
    const lightsAt = (node: number) => network.signalled[node] === 1;
    const givesWay = (node: number) => network.givesWay[node] === 1;
    const offset = Float32Array.from({ length: network.nodeCount }, () => random() * CYCLE_S);

    /** A point `along` a street and `right` of its middle. */
    const pointX = (edge: number, along: number, right: number) =>
        geometry.nodes[from(edge) * 2] + heading[edge * 2] * along - heading[edge * 2 + 1] * right;
    const pointZ = (edge: number, along: number, right: number) =>
        geometry.nodes[from(edge) * 2 + 1] + heading[edge * 2 + 1] * along + heading[edge * 2] * right;

    // Cars begin spread along every lane, then are shuffled so that any number of them, counted
    // from the first, is an even sprinkling of the whole city.
    const starts: [number, number, number][] = [];
    for (let edge = 0; edge < edgeCount; edge++) {
        const usable = leaves[edge] - enters[edge];
        if (blind(edge) || blind(edge ^ 1) || usable < 14) {
            continue;
        }
        for (let lane = 0; lane < LANES_M[rank(edge)].length; lane++) {
            const expected = usable / HEADWAY_M[rank(edge)];
            const cars = Math.min(Math.floor(expected) + (random() < expected % 1 ? 1 : 0), Math.floor(usable / 14));
            for (let car = 0; car < cars; car++) {
                starts.push([edge, lane, enters[edge] + (usable * (car + 0.2 + 0.6 * random())) / cars]);
            }
        }
    }
    for (let index = starts.length - 1; index > 0; index--) {
        const other = Math.floor(random() * (index + 1));
        [starts[index], starts[other]] = [starts[other], starts[index]];
    }
    const cars = Math.min(starts.length, MOST_CARS);

    const edgeOf = new Int32Array(cars);
    const laneOf = new Uint8Array(cars);
    const at = new Float32Array(cars);
    const speed = new Float32Array(cars);
    const pace = new Float32Array(cars);
    const quickness = new Float32Array(cars);
    const timeGap = new Float32Array(cars);
    const model = new Uint8Array(cars);
    const paint = new Uint8Array(cars);
    const load = new Uint8Array(cars);
    // Where each is going next, and its way across the junction while it is in one: a curve from
    // the end of one lane to the start of the next, and how far along it the car is.
    const nextEdge = new Int32Array(cars);
    const nextLane = new Uint8Array(cars);
    const turning = new Uint8Array(cars);
    /** Whether its next junction is a corner to slow for. */
    const corner = new Uint8Array(cars);
    // How far right of the middle of the road it is, which eases toward its lane, and how fast it is easing.
    const side = new Float32Array(cars);
    const drift = new Float32Array(cars);
    const curve = new Float32Array(cars * 8);
    const curveLength = new Float32Array(cars);
    /** The most speed its present curve can be taken at. */
    const steady = new Float32Array(cars);
    /** The way it is pointing, which follows its path round without ever snapping to it. */
    const facing = new Float32Array(cars * 2);
    const through = new Float32Array(cars);

    const shares = MODELS.reduce((sum, each) => sum + each.share, 0);
    const anyModel = () => {
        let roll = random() * shares;
        return MODELS.findIndex((each) => (roll -= each.share) < 0);
    };
    const halfLength = (car: number) => (MODELS[model[car]].long * SCALE) / 2;

    const straightOn = (edge: number, next: number) =>
        heading[edge * 2] * heading[next * 2] + heading[edge * 2 + 1] * heading[next * 2 + 1] > 0.9;
    // The ways on from a junction, and the odds of each added to those before it.
    const ways = new Int32Array(4);
    const upTo = new Float64Array(4);
    const choose = (car: number) => {
        const edge = edgeOf[car];
        const node = to(edge);
        let total = 0;
        let open = 0;
        for (let slot = 0; slot < 4; slot++) {
            const way = city.outEdges[node * 4 + slot];
            if (way === NO_EDGE || way === (edge ^ 1) || blind(way)) {
                continue;
            }
            const ahead = heading[edge * 2] * heading[way * 2] + heading[edge * 2 + 1] * heading[way * 2 + 1];
            const left = heading[edge * 2] * heading[way * 2 + 1] - heading[edge * 2 + 1] * heading[way * 2] < 0;
            // Most traffic goes straight on.
            total += DRAW[rank(way)] * (ahead > 0.7 ? 2.5 : left ? 0.5 : 1);
            ways[open] = way;
            upTo[open++] = total;
        }
        const roll = random() * total;
        // Off the edge of the board, or nowhere to go but back.
        nextEdge[car] = offTheBoard(node) ? -1 : edge ^ 1;
        for (let way = 0; way < open; way++) {
            if (roll < upTo[way]) {
                nextEdge[car] = ways[way];
                break;
            }
        }
        // It stays in its lane across a junction; lanes are changed along a street, not in the middle of a crossing.
        const lanes = nextEdge[car] < 0 ? 1 : LANES_M[rank(nextEdge[car])].length;
        nextLane[car] = Math.min(laneOf[car], lanes - 1);
        corner[car] = nextEdge[car] >= 0 && !straightOn(edge, nextEdge[car]) ? 1 : 0;
    };

    for (let car = 0; car < cars; car++) {
        [edgeOf[car], laneOf[car], at[car]] = starts[car];
        model[car] = anyModel();
        // Buses keep off the side streets.
        if (model[car] === BUS && rank(edgeOf[car]) === 0) {
            model[car] = 0;
        }
        paint[car] = model[car] === TAXI ? YELLOW : model[car] === BUS ? pick(LIVERIES) : pick(PAINTS);
        load[car] = pick(LOADS);
        pace[car] = 0.85 + 0.3 * random();
        quickness[car] =
            MODELS[model[car]].load || model[car] === BUS
                ? HEAVY_ACCELERATION
                : ACCELERATION[0] + ACCELERATION[1] * random();
        timeGap[car] = TIME_GAP_S[0] + TIME_GAP_S[1] * random();
        speed[car] = CRUISE_M_PER_S[rank(edgeOf[car])] * pace[car];
        side[car] = LANES_M[rank(edgeOf[car])][laneOf[car]];
        choose(car);
    }

    // Cars left at the kerb along the collectors, which never move.
    const kerbside: [number, number][] = [];
    for (let edge = 0; edge < edgeCount; edge++) {
        if (rank(edge) !== 1) {
            continue;
        }
        for (let along = enters[edge] + 9; along < leaves[edge] - 9; along += BAY_M) {
            if (random() < BAYS_TAKEN) {
                kerbside.push([edge, along + (random() - 0.5)]);
            }
        }
    }

    // A signal head on a post at the kerb, by the stop line of every street that arrives at a signalled junction.
    const approaches: number[] = [];
    for (let edge = 0; edge < edgeCount; edge++) {
        if (lightsAt(to(edge)) && leaves[edge] - enters[edge] > 12) {
            approaches.push(edge);
        }
    }
    const heads = new Float32Array(approaches.length * FLOATS_PER_BOX);
    const parked = new Float32Array((kerbside.length * 2 + approaches.length) * FLOATS_PER_BOX);
    const boxes = new Float32Array(cars * BOXES_PER_CAR * FLOATS_PER_BOX);
    const glows = new Float32Array(cars * FLOATS_PER_GLOW);
    let writer = boxWriter(parked);
    const pose: Pose = { x: 0, z: 0, ahead: [1, 0], base: 0 };
    /** Stand the pose `along` a street and `right` of its middle, looking the way the street runs. */
    const stand = (edge: number, along: number, right: number) => {
        pose.x = pointX(edge, along, right);
        pose.z = pointZ(edge, along, right);
        pose.ahead[0] = heading[edge * 2];
        pose.ahead[1] = heading[edge * 2 + 1];
    };

    const build = (which: Model, coat: number, cargo: number, grown = 1) => {
        const boxy = which.boxy ? 1 : 0;
        const size = SCALE * grown;
        const forward = which.glass[0];
        const long = which.glass[1];
        const tall = which.glass[2];
        writer.put(pose, 0, 0, 0, which.long * size, which.wide * size, which.body * size, BODY, coat, boxy);
        writer.put(
            pose,
            forward * size,
            0,
            which.body * size,
            long * size,
            (which.wide - 0.16) * size,
            tall * size,
            CABIN,
            coat,
            boxy,
        );
        if (which.load) {
            writer.put(
                pose,
                which.load[0] * size,
                0,
                which.body * size,
                which.load[1] * size,
                which.wide * size,
                which.load[2] * size,
                PROP,
                cargo,
            );
        }
        if (which.sign) {
            writer.put(
                pose,
                forward * size,
                0,
                (which.body + tall) * size,
                0.4 * grown,
                0.95 * grown,
                0.22 * grown,
                PROP,
                LAMP,
            );
        }
    };

    for (const [edge, along] of kerbside) {
        stand(edge, along, PARKING_M);
        build(MODELS[Math.floor(random() * PARKABLE)], pick(PAINTS), 0);
    }
    for (const edge of approaches) {
        stand(edge, leaves[edge] - STOP_LINE_M, ROAD_HALF_WIDTHS_M[rank(edge)] - 0.2);
        writer.put(pose, 0, 0, 0, 0.16, 0.16, 3.4, PROP, STEEL);
    }
    writer = boxWriter(heads);
    for (const edge of approaches) {
        stand(edge, leaves[edge] - STOP_LINE_M, ROAD_HALF_WIDTHS_M[rank(edge)] - 0.2);
        writer.put(pose, 0, 0, 3.4, 0.42, 0.42, 1.0, PROP, SIGNAL_GREEN);
    }
    writer = boxWriter(boxes);

    const moving: Moving = { boxes, count: 0, glows, glowCount: 0 };
    const signals: Moving = {
        boxes: heads,
        count: approaches.length,
        glows: new Float32Array(0),
        glowCount: 0,
        dirty: true,
    };

    // The last car in each lane, for whoever wants to turn into it, and every lane's cars strung together.
    const tail = new Float32Array(edgeCount * 3);
    const first = new Int32Array(edgeCount * 3);
    const behind = new Int32Array(cars);
    let clock = 0;

    /** What the signal at the end of a street shows; green where there is none. */
    const aspect = (edge: number) => {
        const node = to(edge);
        if (!lightsAt(node)) {
            return GREEN;
        }
        const eastWest = Math.abs(heading[edge * 2]) > Math.abs(heading[edge * 2 + 1]);
        const since = (clock + offset[node] + (eastWest ? 0 : CYCLE_S / 2)) % CYCLE_S;
        return since < GREEN_S ? GREEN : since < GREEN_S + AMBER_S ? AMBER : RED;
    };

    /** What a driver does with the pedal: `gap` metres behind something they are closing on at `closing` m/s. */
    const pedal = (car: number, wanted: number, gap: number, closing: number) => {
        const quick = quickness[car];
        const free = 1 - (speed[car] / wanted) ** 4;
        if (gap === Infinity) {
            return quick * free;
        }
        const kept =
            STANDSTILL_M +
            Math.max(speed[car] * timeGap[car] + (speed[car] * closing) / (2 * Math.sqrt(quick * BRAKING)), 0);
        return Math.max(quick * (free - (kept / Math.max(gap, 0.1)) ** 2), -HARDEST_BRAKING);
    };

    // What `look` last found: the cars nearest ahead of and behind a place along a lane, or -1.
    let nearestAhead = -1;
    let nearestAstern = -1;
    const look = (lane: number, along: number, self: number) => {
        nearestAhead = -1;
        nearestAstern = -1;
        for (let other = first[lane]; other >= 0; other = behind[other]) {
            if (other === self) {
                continue;
            }
            if (at[other] > along || (at[other] === along && other < self)) {
                nearestAhead = nearestAhead < 0 || at[other] < at[nearestAhead] ? other : nearestAhead;
            } else {
                nearestAstern = nearestAstern < 0 || at[other] > at[nearestAstern] ? other : nearestAstern;
            }
        }
    };
    const gapBetween = (back: number, front: number) => at[front] - halfLength(front) - at[back] - halfLength(back);
    const following = (car: number, wanted: number, leader: number) =>
        leader < 0
            ? pedal(car, wanted, Infinity, 0)
            : pedal(car, wanted, gapBetween(car, leader), speed[car] - speed[leader]);

    /** Move to the lane beside if that is safe and worth it. */
    const considerChanging = (car: number, wanted: number, leader: number) => {
        const edge = edgeOf[car];
        const lanes = LANES_M[rank(edge)];
        if (
            at[car] < enters[edge] + 10 ||
            at[car] > leaves[edge] - 40 ||
            Math.abs(lanes[laneOf[car]] - side[car]) > 0.3
        ) {
            return;
        }
        const staying = following(car, wanted, leader);
        const present = laneOf[car];
        for (let other = present - 1; other <= present + 1; other += 2) {
            if (other < 0 || other >= lanes.length) {
                continue;
            }
            look(edge * 3 + other, at[car], car);
            const ahead = nearestAhead;
            const astern = nearestAstern;
            if (
                (ahead >= 0 && gapBetween(car, ahead) < STANDSTILL_M) ||
                (astern >= 0 && gapBetween(astern, car) < STANDSTILL_M)
            ) {
                continue;
            }
            const theirs = astern < 0 ? 0 : CRUISE_M_PER_S[rank(edge)] * pace[astern];
            const before = astern < 0 ? 0 : following(astern, theirs, ahead);
            const after = astern < 0 ? 0 : following(astern, theirs, car);
            const gain = following(car, wanted, ahead) - staying + POLITENESS * (after - before);
            if (after > -SAFE_BRAKING && gain > CHANGE_THRESHOLD - (other > present ? KEEP_RIGHT_BIAS : 0)) {
                laneOf[car] = other;
                nextLane[car] = Math.min(other, nextEdge[car] < 0 ? 0 : LANES_M[rank(nextEdge[car])].length - 1);
                return;
            }
        }
    };

    /** One of `roads` at random that is not `not`, or -1 if there is no other. */
    const another = (roads: readonly number[], not: number) => {
        let others = 0;
        for (const road of roads) {
            others += road === not ? 0 : 1;
        }
        let skip = Math.floor(random() * others);
        for (const road of roads) {
            if (road !== not && skip-- === 0) {
                return road;
            }
        }
        return -1;
    };

    const enterJunction = (car: number) => {
        const edge = edgeOf[car];
        let next = nextEdge[car];
        if (next < 0) {
            // Gone from the board; another comes on at a road of the same kind.
            next = another(gateways[rank(edge)], edge ^ 1);
            next = next < 0 ? another(everyGateway, edge ^ 1) : next;
            next = next < 0 ? edge ^ 1 : next;
            edgeOf[car] = next;
            laneOf[car] = Math.min(laneOf[car], LANES_M[rank(next)].length - 1);
            side[car] = LANES_M[rank(next)][laneOf[car]];
            drift[car] = 0;
            at[car] = enters[next];
            choose(car);
            return;
        }

        const ax = heading[edge * 2];
        const az = heading[edge * 2 + 1];
        const bx = heading[next * 2];
        const bz = heading[next * 2 + 1];
        const straight = straightOn(edge, next);
        // Straight on, it holds its line across the junction and finds its lane beyond; round a
        // corner, it comes out in its lane.
        const lanes = LANES_M[rank(next)];
        const lane = lanes[nextLane[car]];
        const bend = ax * bx + az * bz > 0.5;
        const arriving = bend ? Math.min(Math.max(side[car], lanes[0]), lanes[lanes.length - 1]) : lane;
        const x0 = pointX(edge, leaves[edge], side[car]);
        const z0 = pointZ(edge, leaves[edge], side[car]);
        const x3 = pointX(next, enters[next], arriving);
        const z3 = pointZ(next, enters[next], arriving);
        // A curve that leaves along one street and arrives along the other, whatever lies between.
        const chord = Math.hypot(x3 - x0, z3 - z0);
        const reach = chord * (ax * bx + az * bz < -0.5 ? 1.3 : 0.4);
        const bends = car * 8;
        curve[bends] = x0;
        curve[bends + 1] = z0;
        curve[bends + 2] = x0 + ax * reach;
        curve[bends + 3] = z0 + az * reach;
        curve[bends + 4] = x3 - bx * reach;
        curve[bends + 5] = z3 - bz * reach;
        curve[bends + 6] = x3;
        curve[bends + 7] = z3;
        // Between the chord and the three legs round the outside, as any such curve is.
        const legs = reach * 2 + Math.hypot(x3 - x0 - (ax + bx) * reach, z3 - z0 - (az + bz) * reach);
        curveLength[car] = Math.max((chord + legs) / 2, 0.5);
        through[car] = 0;
        side[car] = arriving;
        drift[car] = 0;
        turning[car] = straight ? 1 : 2;
        // No faster than the curve can be taken without the car swinging round: two seconds to a right angle.
        const swing = Math.acos(Math.min(Math.max(ax * bx + az * bz, -1), 1));
        steady[car] = Math.max((0.75 * curveLength[car]) / Math.max(swing, 0.02), 1.5);
        speed[car] = Math.min(speed[car], steady[car]);
    };

    return {
        /** Boxes and lamplight for the scene to draw. */
        moving,
        /** The cars at the kerb and the posts the signals stand on, which never change. */
        parked: {
            boxes: parked,
            count: parked.length / FLOATS_PER_BOX,
            glows: new Float32Array(0),
            glowCount: 0,
            dirty: true,
        } as Moving,
        /** The signals themselves, which change colour. */
        signals,
        cars,

        /**
         * Move every car on by `seconds`. `share` is how much of the traffic is out, from 0 to 1,
         * and `night` how dark it is, which is when lamps light the road.
         */
        drive(seconds: number, share: number, night: number) {
            const dt = Math.min(seconds, 0.1);
            const out = Math.round(cars * Math.min(Math.max(share, 0), 1));
            clock += dt;

            tail.fill(Infinity);
            first.fill(-1);
            for (let car = 0; car < out; car++) {
                const lane = turning[car] ? nextEdge[car] * 3 + nextLane[car] : edgeOf[car] * 3 + laneOf[car];
                if (turning[car]) {
                    tail[lane] = -Infinity;
                } else {
                    tail[lane] = Math.min(tail[lane], at[car] - halfLength(car));
                    behind[car] = first[lane];
                    first[lane] = car;
                }
            }

            for (let car = 0; car < out; car++) {
                const half = halfLength(car);
                if (turning[car]) {
                    const next = nextEdge[car];
                    const cruise = CRUISE_M_PER_S[rank(next)] * pace[car];
                    const wanted = Math.min(cruise, turning[car] === 2 ? TURN_M_PER_S : Infinity, steady[car]);
                    speed[car] = Math.max(speed[car] + Math.max(pedal(car, wanted, Infinity, 0), -BRAKING * 2) * dt, 0);
                    through[car] += (Math.max(speed[car], 1) * dt) / curveLength[car];
                    if (through[car] >= 1) {
                        turning[car] = 0;
                        edgeOf[car] = next;
                        laneOf[car] = nextLane[car];
                        at[car] = enters[next];
                        choose(car);
                    }
                    continue;
                }

                const edge = edgeOf[car];
                const lanes = LANES_M[rank(edge)];
                const node = to(edge);
                const ahead = leaves[edge] - at[car];
                // The speed they would like: the road's, less for a corner or a junction where they must give way.
                let wanted = CRUISE_M_PER_S[rank(edge)] * pace[car];
                const slowFor = corner[car] ? TURN_M_PER_S : givesWay(node) ? YIELD_M_PER_S : Infinity;
                wanted = Math.min(wanted, Math.sqrt(slowFor ** 2 + 2 * BRAKING * Math.max(ahead, 0)));

                look(edge * 3 + laneOf[car], at[car], car);
                let leader = nearestAhead;
                if (lanes.length > 1 && random() < dt / SECONDS_BETWEEN_LOOKS) {
                    considerChanging(car, wanted, leader);
                    look(edge * 3 + laneOf[car], at[car], car);
                    leader = nearestAhead;
                }
                const over = lanes[laneOf[car]] - side[car];
                const sideways = Math.min(DRIFT_M_PER_S, DRIFT_SHARE * speed[car]);
                drift[car] = Math.min(Math.max(over / dt, -sideways), sideways);
                side[car] += drift[car] * dt;

                let push = following(car, wanted, leader);
                let limit = leader < 0 ? Infinity : at[leader] - halfLength(leader) - half - STANDSTILL_M / 2;

                // A red light, or a junction with no room beyond it, is something standing at the
                // line. On amber they stop if they comfortably can and otherwise go.
                const next = nextEdge[car];
                const room = next < 0 || tail[next * 3 + nextLane[car]] > enters[next] + half * 2 + STANDSTILL_M;
                const line = Math.max(leaves[edge] - (lightsAt(node) ? STOP_LINE_M : 0.5) - half, enters[edge]);
                const short = line - at[car];
                const shown = aspect(edge);
                const stops = shown === RED ? short > -1 : shown === AMBER && short > speed[car] ** 2 / (2 * BRAKING);
                if (stops || !room) {
                    push = Math.min(push, pedal(car, wanted, Math.max(short, 0) + STANDSTILL_M, speed[car]));
                    limit = Math.min(limit, Math.max(line, at[car]));
                }

                speed[car] = Math.max(speed[car] + push * dt, 0);
                at[car] += speed[car] * dt;
                if (at[car] > limit) {
                    at[car] = Math.max(limit, at[car] - speed[car] * dt);
                    speed[car] = 0;
                }
                if (at[car] >= leaves[edge]) {
                    enterJunction(car);
                    if (turning[car]) {
                        tail[nextEdge[car] * 3 + nextLane[car]] = -Infinity;
                    }
                }
            }

            for (let head = 0; head < approaches.length; head++) {
                const shown = SIGNAL_GREEN + aspect(approaches[head]);
                if (heads[head * FLOATS_PER_BOX + 10] !== shown) {
                    heads[head * FLOATS_PER_BOX + 10] = shown;
                    signals.dirty = true;
                }
            }

            writer.seek(0);
            let lit = 0;
            for (let car = 0; car < out; car++) {
                const which = MODELS[model[car]];
                const edge = edgeOf[car];
                const hx = heading[edge * 2];
                const hz = heading[edge * 2 + 1];
                let grown = 1;
                let aheadX = hx;
                let aheadZ = hz;
                if (turning[car]) {
                    const bends = car * 8;
                    const u = Math.min(through[car], 1);
                    const v = 1 - u;
                    pose.x =
                        v * v * v * curve[bends] +
                        3 * v * v * u * curve[bends + 2] +
                        3 * v * u * u * curve[bends + 4] +
                        u * u * u * curve[bends + 6];
                    pose.z =
                        v * v * v * curve[bends + 1] +
                        3 * v * v * u * curve[bends + 3] +
                        3 * v * u * u * curve[bends + 5] +
                        u * u * u * curve[bends + 7];
                    const tx =
                        v * v * (curve[bends + 2] - curve[bends]) +
                        2 * v * u * (curve[bends + 4] - curve[bends + 2]) +
                        u * u * (curve[bends + 6] - curve[bends + 4]);
                    const tz =
                        v * v * (curve[bends + 3] - curve[bends + 1]) +
                        2 * v * u * (curve[bends + 5] - curve[bends + 3]) +
                        u * u * (curve[bends + 7] - curve[bends + 5]);
                    const length = Math.hypot(tx, tz);
                    if (length > 1e-4) {
                        aheadX = tx / length;
                        aheadZ = tz / length;
                    }
                } else {
                    pose.x = pointX(edge, at[car], side[car]);
                    pose.z = pointZ(edge, at[car], side[car]);
                    // It points the way it is going, which while it changes lane is a little across the road.
                    if (speed[car] > 0.5) {
                        const tx = hx * speed[car] - hz * drift[car];
                        const tz = hz * speed[car] + hx * drift[car];
                        const length = Math.hypot(tx, tz);
                        aheadX = tx / length;
                        aheadZ = tz / length;
                    }
                    if (offTheBoard(from(edge))) {
                        grown = Math.min((at[car] - enters[edge]) / FADE_M + 0.05, 1);
                    } else if (offTheBoard(to(edge))) {
                        grown = Math.min(Math.max((leaves[edge] - at[car]) / FADE_M, 0.05), 1);
                    }
                }
                const fx = facing[car * 2];
                const fz = facing[car * 2 + 1];
                const off = Math.atan2(fx * aheadZ - fz * aheadX, fx * aheadX + fz * aheadZ);
                // A car that has just come onto the board has no way it was pointing before.
                if (grown >= 1 && (fx !== 0 || fz !== 0) && Math.abs(off) > SWING_PER_S * dt) {
                    const turn = Math.sign(off) * SWING_PER_S * dt;
                    aheadX = fx * Math.cos(turn) - fz * Math.sin(turn);
                    aheadZ = fz * Math.cos(turn) + fx * Math.sin(turn);
                }
                pose.ahead[0] = aheadX;
                pose.ahead[1] = aheadZ;
                facing[car * 2] = aheadX;
                facing[car * 2 + 1] = aheadZ;
                build(which, paint[car], load[car], grown);
                // Whatever a model leaves unused is a box of no size, so every car takes the same room.
                while (writer.count % BOXES_PER_CAR !== 0) {
                    writer.put(pose, 0, 0, -50, 0.01, 0.01, 0.01, PROP, 0);
                }

                if (night > 0.03) {
                    const lamp = lit++ * FLOATS_PER_GLOW;
                    glows[lamp] = pose.x;
                    glows[lamp + 1] = pose.z;
                    glows[lamp + 2] = aheadX;
                    glows[lamp + 3] = aheadZ;
                    glows[lamp + 4] = (which.long * SCALE) / 2;
                    glows[lamp + 5] = (which.wide * SCALE) / 2;
                    glows[lamp + 6] = BEAM;
                    glows[lamp + 7] = grown;
                }
            }
            moving.count = writer.count;
            moving.glowCount = lit;
        },

        /** Where a car is and what it is doing, for tests. */
        inspect(car: number) {
            const edge = edgeOf[car];
            const body = car * BOXES_PER_CAR * FLOATS_PER_BOX;
            return {
                edge,
                rank: rank(edge),
                turning: turning[car] > 0,
                speed: speed[car],
                x: boxes[body],
                z: boxes[body + 1],
                ahead: [boxes[body + 2], boxes[body + 3]],
                from: [geometry.nodes[from(edge) * 2], geometry.nodes[from(edge) * 2 + 1]],
                heading: [heading[edge * 2], heading[edge * 2 + 1]],
                span: span[edge],
            };
        },
    };
}
