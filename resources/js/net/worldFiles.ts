/** Decoders for the files written by `sim:export`. Layouts are documented in `crates/city-sim`. */

import { HEADER_LEN } from './protocol';

export const NO_EDGE = 0xffff;
export const UNITS_PER_M = 256;

export interface CityPack {
    columns: number;
    rows: number;
    /** `x, y` per intersection, in 1/256 m. */
    nodes: Uint32Array;
    /** `from, to, len` per directed street; a street's opposite direction is at `index ^ 1`. */
    edges: Uint16Array;
    /** Four out-edge slots per intersection, padded with `NO_EDGE`. */
    outEdges: Uint16Array;
    /** One class per street, the pair of edges at twice its index: local, collector, arterial, highway. */
    roads: Uint8Array;
    /** `x, y, half the water's width` per point along the middle of the river, west to east, in 1/256 m. */
    river: Int32Array;
}

export interface Replay {
    population: number;
    ticks: number;
    homes: Uint16Array;
    /** Byte offset of each tick frame within `view`. */
    frames: Uint32Array;
    maxDeparts: number;
    view: DataView;
    final: { state: Uint8Array; edge: Uint16Array; offset: Uint16Array; dest: Uint16Array; speed: Uint8Array };
}

/** One day and night in the city, in ticks; `TICKS_PER_DAY` in `crates/city-sim/src/world.rs`. */
export const TICKS_PER_DAY = 864_000;

export interface Keyframe {
    epoch: number;
    tick: number;
    population: number;
    /** Ticks past midnight at `tick`, out of `TICKS_PER_DAY`. */
    timeOfDay: number;
    /** Four `u32` per citizen, in the layout `engine/citizens.ts` documents. */
    agents: Uint32Array<ArrayBuffer>;
}

export function decodeKeyframe(buffer: ArrayBuffer): Keyframe {
    const view = new DataView(buffer);
    expectMagic(view, 'KEYF');

    const epoch = view.getUint16(6, true);
    const tick = view.getUint32(8, true);
    const population = view.getUint32(12, true);

    const timeOfDay = view.getUint32(16, true);

    let cursor = 20;
    const state = new Uint8Array(buffer, cursor, population);
    const speed = new Uint8Array(buffer, (cursor += population), population);
    cursor += population;
    const wide = (column: number, agent: number) => view.getUint16(cursor + (column * population + agent) * 2, true);

    // What each citizen is out to buy, so that someone joining sees errands already under way.
    const errand = new Uint8Array(buffer, cursor + population * 6, population);

    const agents = new Uint32Array(population * 4);
    for (let agent = 0; agent < population; agent++) {
        const position = wide(0, agent) | (wide(1, agent) << 16);
        agents[agent * 4] = position;
        agents[agent * 4 + 1] = wide(2, agent) | (speed[agent] << 16) | (state[agent] << 24);
        agents[agent * 4 + 2] = position;
        agents[agent * 4 + 3] = errand[agent];
    }

    return { epoch, tick, population, timeOfDay, agents };
}

export const FLOATS_PER_BOX = 12;

/** Something that can be leased; see `crates/city-sim/src/skyline.rs`. */
export interface Parcel {
    /** Where the parcel is in the pack: a flat when below the number of flats, otherwise a box. */
    building: number;
    /** The intersection customers arrive at. */
    door: number;
    /** 0 side street, 1 main street, 2 market square. */
    tier: number;
    /** 0 shopfront, 1 corner store, 2 pavilion, 3 concession, 4 office, 5 warehouse, 6 yard. */
    kind: number;
}

export interface Skyline {
    /** Twelve floats per patch of ground, in the layout `shaders/city/flats.wgsl` reads. */
    flats: Float32Array<ArrayBuffer>;
    /** Twelve floats per box, in the layout `shaders/city/box.wgsl` reads. */
    boxes: Float32Array<ArrayBuffer>;
    /** Buildings come first; rooftop clutter, street furniture and trees follow and can be left undrawn. */
    structures: number;
    /** Every box, drawn or not. */
    total: number;
    /** The last of the boxes are the crowns of the trees, which `shaders/city/trees.wgsl` draws. */
    crowns: number;
    parcels: Parcel[];
}

const SKYLINE_VERSION = 2;
/** The kind of box that is a tree's crown. */
const TREE = 1;
const SKYLINE_HEADER_BYTES = 24;

export function decodeSkyline(buffer: ArrayBuffer): Skyline {
    const view = new DataView(buffer);
    expectMagic(view, 'LOTS');
    if (view.getUint16(4, true) !== SKYLINE_VERSION) {
        throw new Error('This skyline was packed for another version of the city.');
    }

    const flatCount = view.getUint32(8, true);
    const structures = view.getUint32(12, true);
    const total = view.getUint32(16, true) - flatCount;
    const parcelCount = view.getUint32(20, true);
    const flats = new Float32Array(buffer, SKYLINE_HEADER_BYTES, flatCount * FLOATS_PER_BOX);
    const boxes = new Float32Array(buffer, SKYLINE_HEADER_BYTES + flats.byteLength, total * FLOATS_PER_BOX);

    const parcels: Parcel[] = [];
    let cursor = SKYLINE_HEADER_BYTES + flats.byteLength + boxes.byteLength;
    for (; parcels.length < parcelCount; cursor += 8) {
        parcels.push({
            building: view.getUint32(cursor, true),
            door: view.getUint16(cursor + 4, true),
            tier: view.getUint8(cursor + 6),
            kind: view.getUint8(cursor + 7),
        });
    }

    let crowns = 0;
    while (crowns < total - structures && boxes[(total - crowns - 1) * FLOATS_PER_BOX + 9] === TREE) {
        crowns++;
    }

    return { flats, boxes, structures, total, crowns, parcels };
}

const CITY_VERSION = 2;

export function decodeCity(buffer: ArrayBuffer): CityPack {
    const view = new DataView(buffer);
    expectMagic(view, 'CITY');
    if (view.getUint16(4, true) !== CITY_VERSION) {
        throw new Error('This city was packed for another version of the game.');
    }

    const columns = view.getUint16(6, true);
    const rows = view.getUint16(8, true);
    const nodeCount = columns * rows;
    const edgeCount = view.getUint32(20, true);

    let cursor = 24;
    const nodes = new Uint32Array(buffer.slice(cursor, (cursor += nodeCount * 8)));
    const edges = new Uint16Array(buffer.slice(cursor, (cursor += edgeCount * 6)));
    const outEdges = new Uint16Array(buffer.slice(cursor, (cursor += nodeCount * 8)));
    const roads = new Uint8Array(buffer.slice(cursor, (cursor += edgeCount / 2)));
    // The river is drawn from the skyline; its course is here for whatever sails on it.
    cursor = Math.ceil(cursor / 4) * 4;
    const reaches = cursor < buffer.byteLength ? view.getUint32(cursor, true) : 0;
    const river = new Int32Array(buffer.slice(cursor + 4, cursor + 4 + reaches * 12));

    return { columns, rows, nodes, edges, outEdges, roads, river };
}

export function decodeReplay(buffer: ArrayBuffer): Replay {
    const view = new DataView(buffer);
    expectMagic(view, 'RPLY');

    const population = view.getUint32(8, true);
    const ticks = view.getUint32(12, true);

    let cursor = 20;
    const homes = new Uint16Array(buffer.slice(cursor, (cursor += population * 2)));

    const frames = new Uint32Array(ticks);
    let maxDeparts = 0;
    for (let tick = 0; tick < ticks; tick++) {
        const len = view.getUint32(cursor, true);
        frames[tick] = cursor + 4;
        // Each departure takes at least four bytes, which bounds the count without decoding it.
        maxDeparts = Math.max(maxDeparts, Math.ceil((len - HEADER_LEN) / 4));
        cursor += 4 + len;
    }

    const bytes = (length: number) => buffer.slice(cursor, (cursor += length));
    const final = {
        state: new Uint8Array(bytes(population)),
        edge: new Uint16Array(bytes(population * 2)),
        offset: new Uint16Array(bytes(population * 2)),
        dest: new Uint16Array(bytes(population * 2)),
        speed: new Uint8Array(bytes(population)),
    };

    return { population, ticks, homes, frames, maxDeparts, view, final };
}

function expectMagic(view: DataView, magic: string) {
    for (let index = 0; index < magic.length; index++) {
        if (view.getUint8(index) !== magic.charCodeAt(index)) {
            throw new Error(`not a ${magic} file`);
        }
    }
}
