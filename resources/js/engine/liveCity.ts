import { frameLoop, init, surface, timer } from 'vgpu';

import { joinWorld } from '../net/liveFeed';
import { decodeTick } from '../net/protocol';
import { FLOATS_PER_BOX, type Skyline, decodeCity, decodeSkyline } from '../net/worldFiles';
import { createBirds } from './birds';
import { orbitCamera } from './camera';
import { type Citizens, type ShopLight, createCitizens } from './citizens';
import { cityGeometry } from './cityGeometry';
import { QUALITIES, type Quality, createCityScene } from './cityScene';
import { createFleet } from './fleet';
import { type FrameReport, frameMeter } from './frameMeter';
import { SANTA_BOXES, fly, whereabouts } from './santa';
import { darkness } from './timeOfDay';
import { busyness, createTraffic } from './traffic';

export interface LiveCityStats extends FrameReport {
    status: string;
    citizens: number;
    drawn: number;
    tick: number;
    /** Tick frames received but not yet played. */
    buffered: number;
    kbps: number;
    /** Fraction of the city's day; see `skyAt`. */
    day: number;
    quality: Quality;
    /** Buildings, trees and other boxes drawn. */
    boxes: number;
    /** Milliseconds the GPU spent on each stage of the last measured frame; empty where the browser will not say. */
    gpuMs: Record<string, number>;
}

/** Where the camera stood for the frame on screen, for laying things over the picture. */
export interface Viewpoint {
    viewProj: Float32Array;
    /** The canvas in CSS pixels. */
    width: number;
    height: number;
}

export interface LiveCity {
    /** Three floats for each parcel, by its number: a point just above it, in metres. */
    readonly parcelAnchors: Float32Array;
    viewpoint(): Viewpoint | undefined;
    /** Bring a parcel to the middle of the picture. */
    visit(parcel: number): void;
    /** Say which parcels have a shop trading and in what, so that the city can show their custom. */
    showShops(shops: readonly TradingShop[]): void;
    /** Pick out one parcel's shop: only citizens on their way to it stay bright. Pass nothing to stop. */
    pickOut(parcel?: number): void;
    /** How many customers a minute a parcel's shop is serving just now, or nothing if none trades there. */
    customersAMinute(parcel: number): number | undefined;
    /** Whether the sleigh is out today. */
    readonly santa: boolean;
    /** Swing round to the sleigh and stay with it until the next drag. */
    followSanta(): void;
    /** Circle the middle of the city from low down, as a shop window for it; pass `false` to return to the usual view. */
    showOff(on: boolean): void;
    /** Hold the light at one moment of the day, or pass `undefined` to follow the city's clock again. */
    setDay(day: number | undefined): void;
    setQuality(quality: Quality): void;
    stop(): void;
}

export interface TradingShop {
    /** The parcel's number in the skyline. */
    parcel: number;
    /** The intersection its customers arrive at. */
    door: number;
    /** One more than the trade's place in `TRADES`. */
    errand: number;
}

export interface LiveCityOptions {
    day?: number;
    quality?: Quality;
    /** Aborting this while the city is still opening abandons the downloads and opens nothing. */
    leaving?: AbortSignal;
    /** Open looking at this place, in metres from the middle of the city, instead of the opening move. */
    look?: { x: number; z: number; distance: number; tilt?: number; turn?: number };
    /** Measure how long the GPU spends on each stage. Unreliable on tile-based GPUs, where passes overlap. */
    timers?: boolean;
    /** Send the sleigh out. */
    santa?: boolean;
}

/**
 * Where the city opens: over the highway's bridge east of downtown, with the carnival pier, the riverside
 * park and the towers all in the picture. Metres from the middle of the city, then degrees.
 */
const OPENING = { x: 835, z: 160, distance: 400, tilt: 36, turn: 45 };

const TICK_MS = 100;
/** Frames to keep in hand, so that network jitter does not stall the city. */
const TARGET_BUFFER = 2;
const MAX_TICKS_PER_FRAME = 60;
/** A frame this slow, sustained for a few seconds, drops the quality one tier. It never climbs back by itself. */
const SLOW_FRAME_MS = 24;
const SLOW_REPORTS_BEFORE_STEPPING_DOWN = 6;

/** Draws the live city, stepping citizens on the GPU as tick frames arrive from the server. */
export async function runLiveCity(
    canvas: HTMLCanvasElement,
    onStats: (stats: LiveCityStats) => void,
    options: LiveCityOptions = {},
): Promise<LiveCity> {
    const [city, routing, skyline] = await Promise.all([
        fetchBytes('/api/world/city', options.leaving).then(decodeCity),
        fetchBytes('/api/world/routing', options.leaving),
        fetchBytes('/api/world/skyline', options.leaving).then(decodeSkyline),
    ]);

    // Timing passes is asked for by name: it needs a feature that browsers may withhold, and with it
    // on, reading the count of citizens in view back from the GPU logs a validation error.
    const power = { powerPreference: 'high-performance' } as const;
    let canTime = options.timers ?? false;
    const gpu = canTime
        ? await init({ ...power, requiredFeatures: ['timestamp-query'] }).catch(() => {
              canTime = false;
              return init(power);
          })
        : await init(power);
    const passTimer = canTime ? timer(gpu) : undefined;
    let gpuMs: Record<string, number> = {};
    passTimer?.onResults((spans) => (gpuMs = stages(spans)));
    const output = surface(gpu, canvas, { dpr: [1, 2], clearColor: [0.165, 0.129, 0.251, 1] });
    // Traffic and boats are scenery of this browser's own; the simulation knows nothing of them.
    const geometry = cityGeometry(city);
    const traffic = createTraffic(city, geometry);
    const fleet = createFleet(geometry);
    const birds = createBirds(geometry);
    const scene = await createCityScene(gpu, output, city, skyline, options.quality ?? 'ultra', passTimer, [
        traffic.parked,
        traffic.signals,
        traffic.moving,
        fleet.moving,
        birds.moving,
    ]);
    if (options.leaving?.aborted) {
        scene.dispose();
        gpu.dispose();
        throw new DOMException('The page was left while the city was opening.', 'AbortError');
    }
    const camera = orbitCamera(canvas, 900);
    const parcelAnchors = anchors(skyline);
    let viewProj: Float32Array | undefined;
    const sleigh = options.santa ? new Float32Array(SANTA_BOXES * FLOATS_PER_BOX) : undefined;
    const meter = frameMeter();
    if (options.look) {
        camera.lookAt(options.look.x, options.look.z, options.look.distance, options.look.tilt, options.look.turn);
    } else {
        camera.lookAt(OPENING.x, OPENING.z, OPENING.distance, OPENING.tilt, OPENING.turn);
        if (!window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
            camera.revealFrom({ distance: 90, pitch: 0.2, yaw: 0.25 }, 7);
        }
    }

    let citizens: Citizens | undefined;
    // Kept here because the citizens are made, and remade, after the page has said what it wants shown.
    let lights: (ShopLight & { parcel: number })[] = [];
    let pickedOut: number | undefined;
    const show = (created: Citizens | undefined) => {
        created?.showShops(lights);
        created?.pickOut(lights.find((light) => light.parcel === pickedOut));
    };
    let custom: Float32Array | undefined;
    let building = false;
    let queue: ArrayBuffer[] = [];
    let played = 0;
    // In ticks. The GPU holds tick `played`; the picture shown sits between it and the tick before.
    let playhead = 0;
    let lastFrameAt = performance.now();
    let status = 'connecting…';
    let drawn = 0;
    let receivedBytes = 0;
    let stopped = false;
    let fixedDay = options.day;
    let slowReports = 0;

    const leave = joinWorld({
        onStatus: (next) => (status = next),
        onTick: (frame) => {
            queue.push(frame);
            receivedBytes += frame.byteLength;
        },
        onKeyframe: (keyframe) => {
            queue = [];
            played = keyframe.tick;
            playhead = keyframe.tick;

            if (citizens?.population === keyframe.population) {
                citizens.load(keyframe.agents);
                return;
            }
            // Every citizen can set off at most once per tick, which bounds a tick's departures.
            building = true;
            void createCitizens(gpu, output, city, routing, keyframe.population, keyframe.population).then(
                (created) => {
                    created.load(keyframe.agents);
                    show(created);
                    citizens = created;
                    building = false;
                },
            );
        },
    });

    const loop = frameLoop(gpu, (frame) => {
        const started = performance.now();
        const elapsed = started - lastFrameAt;
        lastFrameAt = started;

        if (citizens && !building) {
            // Play slightly faster with frames to spare and slightly slower when running dry...
            const rate = Math.min(2, Math.max(0.9, 1 + 0.1 * (queue.length - TARGET_BUFFER)));
            playhead += (elapsed / TICK_MS) * rate;

            for (let budget = MAX_TICKS_PER_FRAME; playhead > played && queue.length > 0 && budget > 0; budget--) {
                const next = queue.shift()!;
                citizens.step(decodeTick(new DataView(next), 0, citizens.pendingDeparts).departs);
                played++;
            }
            playhead = Math.min(playhead, played);
        }

        const [width, height] = output.size;
        const day = fixedDay ?? localDay();
        const view = camera.view(width / height);
        viewProj = view.viewProj;
        if (scene.traffic > 0) {
            traffic.drive(elapsed / 1000, scene.traffic * busyness(day), darkness(day));
            fleet.sail(Date.now() / 1000);
            birds.fly(elapsed / 1000, Date.now() / 1000);
        }
        scene.render(frame, {
            view,
            citizens: building ? undefined : citizens,
            alpha: playhead - (played - 1),
            day,
            seconds: (started / 1000) % 3600,
            santa: sleigh && fly(Date.now() / 1000, sleigh),
        });

        const report = meter.record(started, performance.now());
        if (report) {
            slowReports = report.frameMsP95 > SLOW_FRAME_MS && !document.hidden ? slowReports + 1 : 0;
            const tier = QUALITIES.indexOf(scene.quality);
            if (slowReports >= SLOW_REPORTS_BEFORE_STEPPING_DOWN && tier + 1 < QUALITIES.length) {
                scene.setQuality(QUALITIES[tier + 1]);
                slowReports = 0;
            }

            onStats({
                status,
                citizens: citizens?.population ?? 0,
                drawn,
                tick: played,
                buffered: queue.length,
                kbps: (receivedBytes * 8) / 500,
                day,
                quality: scene.quality,
                boxes: scene.boxes,
                gpuMs,
                ...report,
            });
            receivedBytes = 0;
            setTimeout(() => {
                if (!stopped && citizens) {
                    void citizens.drawnCount().then((count) => (drawn = count));
                    void citizens.custom().then((rates) => (custom = rates));
                }
            }, 0);
        }
    });

    return {
        parcelAnchors,
        viewpoint: () => viewProj && { viewProj, width: canvas.clientWidth, height: canvas.clientHeight },
        visit(parcel) {
            if (parcel * 3 + 2 < parcelAnchors.length) {
                camera.glideTo(parcelAnchors[parcel * 3], parcelAnchors[parcel * 3 + 2], 260);
            }
        },
        showShops(shops) {
            lights = shops
                .filter((shop) => shop.parcel * 3 + 2 < parcelAnchors.length)
                .map((shop) => ({
                    ...shop,
                    x: parcelAnchors[shop.parcel * 3],
                    roof: parcelAnchors[shop.parcel * 3 + 1] - ANCHOR_CLEARANCE_M,
                    z: parcelAnchors[shop.parcel * 3 + 2],
                }));
            show(citizens);
        },
        pickOut(parcel) {
            pickedOut = parcel;
            show(citizens);
        },
        customersAMinute(parcel) {
            const light = lights.find((each) => each.parcel === parcel);
            return light && citizens && custom ? custom[citizens.slot(light)] : undefined;
        },
        santa: sleigh !== undefined,
        followSanta: () => camera.follow(() => whereabouts(Date.now() / 1000), 225, 200),
        showOff(on) {
            const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
            if (on) {
                camera.circle(SHOW_OFF, still ? 0 : 0.035, still ? 0.001 : 9);
            } else {
                camera.comeHome(still ? 0.001 : 2.5);
            }
        },
        setDay: (next) => (fixedDay = next),
        setQuality(quality) {
            scene.setQuality(quality);
            slowReports = 0;
        },
        stop() {
            stopped = true;
            leave();
            loop.stop();
            scene.dispose();
            camera.dispose();
            gpu.dispose();
        },
    };
}

/** How far through the day it is where the player is: the city's light keeps their own clock. */
function localDay(): number {
    const now = new Date();
    return (now.getHours() * 3600 + now.getMinutes() * 60 + now.getSeconds() + now.getMilliseconds() / 1000) / 86_400;
}

const ANCHOR_CLEARANCE_M = 4;
const SHOW_OFF = { distance: 560, pitch: 0.22 };

function anchors(skyline: Skyline): Float32Array {
    const flats = skyline.flats.length / FLOATS_PER_BOX;
    const out = new Float32Array(skyline.parcels.length * 3);
    skyline.parcels.forEach((parcel, number) => {
        if (parcel.building < flats) {
            const corners = skyline.flats.subarray(parcel.building * FLOATS_PER_BOX);
            out[number * 3] = (corners[0] + corners[2] + corners[4] + corners[6]) / 4;
            out[number * 3 + 1] = ANCHOR_CLEARANCE_M;
            out[number * 3 + 2] = (corners[1] + corners[3] + corners[5] + corners[7]) / 4;
        } else {
            const box = skyline.boxes.subarray((parcel.building - flats) * FLOATS_PER_BOX);
            out[number * 3] = box[0];
            out[number * 3 + 1] = box[6] + box[7] + ANCHOR_CLEARANCE_M;
            out[number * 3 + 2] = box[1];
        }
    });
    return out;
}

async function fetchBytes(url: string, signal?: AbortSignal): Promise<ArrayBuffer> {
    // Without this a reload can wait many seconds on the browser's cache lock for a download the
    // page before it abandoned, though the server already says these are not to be stored.
    const response = await fetch(url, { cache: 'no-store', signal });
    if (!response.ok) {
        throw new Error(`${url} responded ${response.status}`);
    }
    return response.arrayBuffer();
}

/** Pass timings with the bloom chain's ten small passes added up. */
function stages(spans: Readonly<Record<string, number>>): Record<string, number> {
    const totals: Record<string, number> = {};
    for (const [name, ms] of Object.entries(spans)) {
        const stage = name.startsWith('bloom') ? 'bloom' : name;
        totals[stage] = (totals[stage] ?? 0) + ms;
    }
    return totals;
}
