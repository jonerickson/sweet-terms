import { type Draw, type Frame, type Gpu, type StorageBuffer, type Surface, compute, draw, storage } from 'vgpu';

import type { CityPack } from '../net/worldFiles';
import arriveShader from '../shaders/agents/arrive.wgsl';
import cullShader from '../shaders/agents/cull.wgsl';
import departShader from '../shaders/agents/depart.wgsl';
import settleShader from '../shaders/agents/settle.wgsl';
import spriteShader from '../shaders/agents/sprites.wgsl';
import streetShader from '../shaders/agents/streets.wgsl';
import tickShader from '../shaders/agents/tick.wgsl';
import { focalLength } from './camera';
import { type CityGeometry, ROAD_HALF_WIDTHS_M, cityGeometry } from './cityGeometry';

/** The state of a citizen who is on the street: `WALKING` in the shaders under `shaders/agents`. */
export const WALKING = 1;

const AGENT_BYTES = 16;
/** The width of a kerb; `KERB_M` in `shaders/city/roads.wgsl`. */
const KERB_M = 0.9;
/** A door's warmth is kept for each intersection and each of this many errands; `arrive.wgsl`. */
const ERRANDS = 8;
const MOST_SHOPS = 1024;
/** Customers a minute for each unit of a door's warmth: what `settle.wgsl` lets fade each tick, ten ticks a second. */
const CUSTOMERS_A_MINUTE = (1 - 0.98) * 10 * 60;

/** A shop for the city to show trading: where its beam stands, and the door and trade its customers make for. */
export interface ShopLight {
    x: number;
    roof: number;
    z: number;
    door: number;
    /** One more than the trade's place in `TRADES`. */
    errand: number;
}

export type Citizens = Awaited<ReturnType<typeof createCitizens>>;

/**
 * Every citizen, held and stepped on the GPU. Citizens advance one tick at a time from departure
 * records alone, exactly as `city_sim::mirror::Mirror` does, and are interpolated between ticks for drawing.
 *
 * Agent layout, four `u32`: `edge | offset << 16`, `dest | speed << 16 | state << 24`, the first
 * word as of the previous tick, and the errand they are on, which only the picture reads.
 */
export async function createCitizens(
    gpu: Gpu,
    output: Surface,
    city: CityPack,
    routing: ArrayBuffer,
    population: number,
    maxDepartsPerTick: number,
    world: CityGeometry = cityGeometry(city),
) {
    const nodeCount = city.columns * city.rows;
    const groups = Math.ceil(population / 256);

    const agents = storage(gpu, population * AGENT_BYTES);
    const edges = storage(gpu, world.edges.byteLength, 'read');
    const outEdges = storage(gpu, world.outEdges.byteLength, 'read');
    const nodes = storage(gpu, world.nodes.byteLength, 'read');
    const streets = storage(gpu, world.streets.byteLength, 'read');
    const hops = storage(gpu, routing.byteLength, 'read');
    edges.write(world.edges);
    outEdges.write(world.outEdges);
    nodes.write(world.nodes);
    streets.write(world.streets);
    hops.write(routing);
    // Walkers keep to the kerb on the right of the way they are going, and the traffic to the lanes between.
    const kerbs = storage(gpu, (city.edges.length / 3) * 4, 'read');
    kerbs.write(kerbOffsets(city));

    // A strip of footfall stops where its street meets another, at the back of that road's kerb.
    const setbacks = storage(gpu, (city.edges.length / 3) * 8, 'read');
    setbacks.write(strip(city, world.roads));

    const pendingDeparts = new Uint32Array(Math.max(1, maxDepartsPerTick) * 2);
    const departs = storage(gpu, pendingDeparts.byteLength, 'read');
    const visible = storage(gpu, population * AGENT_BYTES);
    const args = storage(gpu, 16, { access: 'read-write', indirect: true });
    const emptyDraw = new Uint32Array([6, 0, 0, 0]);

    // What the eye is shown of the arithmetic: customers lately through each door, and walkers
    // lately on each kerb. Counted on the GPU as the ticks are played, and never read back.
    const arrived = storage(gpu, nodeCount * ERRANDS * 4);
    const afoot = storage(gpu, world.edges.byteLength / 2);
    const warmth = storage(gpu, nodeCount * ERRANDS * 4);
    const tread = storage(gpu, world.edges.byteLength / 2);
    const doors = storage(gpu, MOST_SHOPS * 16, 'read');
    let shops = 0;
    let focus = 0;

    const tick = compute(gpu, tickShader, { set: { params: { nodeCount }, agents, edges, outEdges, hops } });
    const arrive = compute(gpu, arriveShader, { set: { agents, arrived, afoot } });
    const settle = compute(gpu, settleShader, { set: { arrived, afoot, warmth, tread } });
    const depart = compute(gpu, departShader, { set: { agents, outEdges, hops, departs } });
    const cull = compute(gpu, cullShader, { set: { agents, edges, nodes, visible, args, kerbs } });
    // Only `render` draws with these, and the city never calls it: they are made when it is first asked for.
    let bare: { roads: Draw; sprites: Draw } | undefined;
    await Promise.all([tick.compile(), depart.compile(), cull.compile(), arrive.compile(), settle.compile()]);

    return {
        population,
        /** Scratch space for one tick's departures, as `[agent, dest | speed << 16]` pairs. */
        pendingDeparts,

        /** Replace every citizen, as when a keyframe arrives. */
        load(packed: Uint32Array<ArrayBuffer>) {
            agents.write(packed);
        },

        /** Advance one tick, then apply the first `departCount` pairs of `pendingDeparts`. */
        step(departCount: number) {
            // Each call submits on its own: buffer writes are not ordered within a shared frame...
            tick.dispatch(groups);
            arrive.dispatch(groups);
            settle.dispatch(Math.ceil((nodeCount * ERRANDS) / 256));
            if (departCount > 0) {
                departs.write(pendingDeparts);
                depart.set({ params: { nodeCount, departCount } });
                depart.dispatch(Math.ceil(departCount / 64));
            }
        },

        /** Where each walking citizen in view stands, as of the last `cull`. */
        visible,
        /** The tables the footfall on the kerbs is drawn from, one entry for each direction of each street. */
        streets: { edges, nodes, kerbs, tread, setbacks, count: world.edges.length / 2 },
        /** Every trading shop's beam, and the warmth it is drawn as tall as. */
        doors,
        warmth,
        get shops() {
            return shops;
        },
        /** The slot in `warmth` of the shop being picked out, plus one; zero for none. */
        get focusSlot() {
            return focus === 0 ? 0 : ((focus & 0xfffff) - 1) * ERRANDS + (focus >>> 20) + 1;
        },

        /** Say which shops are trading, so that each gets its beam. */
        showShops(lights: readonly ShopLight[]) {
            shops = Math.min(lights.length, MOST_SHOPS);
            const packed = new Float32Array(Math.max(shops, 1) * 4);
            lights.slice(0, shops).forEach((light, index) => {
                packed.set([light.x, light.roof, light.z, light.door * ERRANDS + light.errand], index * 4);
            });
            doors.write(packed);
        },

        /** Pick out one shop: everyone not on their way to it is drawn faintly. Pass nothing to stop. */
        pickOut(shop?: Pick<ShopLight, 'door' | 'errand'>) {
            focus = shop ? ((shop.door + 1) | (shop.errand << 20)) >>> 0 : 0;
        },

        /** Indirect draw arguments counting the citizens in `visible`. */
        drawArgs: args,

        /** Gather the walking citizens in view, `alpha` of the way from the previous tick. */
        cull(frame: Frame, viewProj: Float32Array, alpha: number) {
            args.write(emptyDraw);
            cull.set({ params: { viewProj, alpha, focus } });
            frame.computePass((pass) => pass.dispatch(cull, groups));
        },

        /** Draw the bare streets and citizens, with no scenery: the view the measurement spikes use. */
        render(frame: Frame, viewProj: Float32Array, alpha: number) {
            const [width, height] = output.size;

            bare ??= {
                roads: draw(gpu, {
                    shader: streetShader,
                    vertices: 6,
                    instances: world.streets.length / 4,
                    set: { streets },
                }),
                sprites: draw(gpu, { shader: spriteShader, vertices: 6, blend: 'premultiplied', set: { visible } }),
            };
            const { roads, sprites } = bare;

            this.cull(frame, viewProj, alpha);
            roads.set({ params: { viewProj } });
            sprites.set({
                params: { viewProj, viewport: [width, height], focal: focalLength(height), count: population },
            });

            frame.pass(output, (pass) => {
                pass.draw(roads);
                pass.draw(sprites, { indirect: args });
            });
        },

        /** Customers a minute lately through each door, by intersection and errand. Call outside the frame callback. */
        async custom(): Promise<Float32Array> {
            const rates = new Float32Array(await warmth.read());
            for (let slot = 0; slot < rates.length; slot++) {
                rates[slot] *= CUSTOMERS_A_MINUTE;
            }
            return rates;
        },

        /** The slot in `custom` of one shop. */
        slot: (shop: Pick<ShopLight, 'door' | 'errand'>) => shop.door * ERRANDS + shop.errand,

        /** How many citizens the last submitted frame drew. Call outside the frame callback. */
        async drawnCount(): Promise<number> {
            return new Uint32Array(await args.read())[1] ?? 0;
        },

        async read(): Promise<Uint32Array> {
            return new Uint32Array(await agents.read());
        },

        /** Give back what these citizens hold on the GPU, as when a city of another size takes their place. */
        dispose() {
            [tick, arrive, settle, depart, cull, bare?.roads, bare?.sprites].forEach((pipeline) => pipeline?.dispose());
            [
                agents,
                edges,
                outEdges,
                nodes,
                streets,
                hops,
                kerbs,
                setbacks,
                departs,
                visible,
                args,
                arrived,
                afoot,
                warmth,
                tread,
                doors,
            ].forEach(free);
        },
    };
}

/** vgpu frees a buffer with its device, and its handle can free one sooner, though the type it gives out does not say so. */
function free(buffer: StorageBuffer) {
    (buffer as StorageBuffer & { destroy?: () => void }).destroy?.();
}

/** The middle of the kerb, in metres from the middle of the road, for each direction of each street. */
function kerbOffsets(city: CityPack): Float32Array<ArrayBuffer> {
    const offsets = new Float32Array(city.edges.length / 3);
    for (let edge = 0; edge < offsets.length; edge++) {
        offsets[edge] = ROAD_HALF_WIDTHS_M[city.roads[edge >> 1]] - KERB_M / 2;
    }
    return offsets;
}

/** For each direction of each street, how far from its start and from its end the road it meets reaches, in metres. */
function strip(city: CityPack, roads: Float32Array): Float32Array<ArrayBuffer> {
    const setbacks = new Float32Array((city.edges.length / 3) * 2);
    for (let edge = 0; edge < setbacks.length / 2; edge++) {
        const street = edge >> 1;
        // A street's two directions are stored together, the second running back along the first.
        const [first, last] = [roads[street * 4 + 1], roads[street * 4 + 2]];
        setbacks[edge * 2] = edge % 2 === 0 ? first : last;
        setbacks[edge * 2 + 1] = edge % 2 === 0 ? last : first;
    }
    return setbacks;
}
