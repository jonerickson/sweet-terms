import { frameLoop, init, surface } from 'vgpu';

import { orbitCamera } from '../../engine/camera';
import { WALKING, createCitizens } from '../../engine/citizens';
import { type FrameReport, frameMeter } from '../../engine/frameMeter';
import { decodeTick } from '../../net/protocol';
import { type Replay, decodeCity, decodeReplay } from '../../net/worldFiles';

export interface ReplayStats extends FrameReport {
    citizens: number;
    drawn: number;
    tick: number;
    ticks: number;
    /** Result of comparing the GPU's citizens against the server's at the end of the last full playthrough. */
    verdict: string;
}

const TICK_MS = 100;
const MAX_TICKS_PER_FRAME = 60;

/**
 * Plays a recorded stretch of city life entirely on the GPU, then compares every citizen with where
 * the server says they ended up.
 */
export async function runReplay(
    canvas: HTMLCanvasElement,
    speed: number,
    onStats: (stats: ReplayStats) => void,
): Promise<() => void> {
    const [city, routing, replay] = await Promise.all([
        fetchBytes('/world/city.bin').then(decodeCity),
        fetchBytes('/world/routing.bin'),
        fetchBytes('/world/replay.bin').then(decodeReplay),
    ]);

    const gpu = await init({ powerPreference: 'high-performance' });
    const output = surface(gpu, canvas, { dpr: [1, 2], clearColor: [0.165, 0.129, 0.251, 1] });
    const citizens = await createCitizens(gpu, output, city, routing, replay.population, replay.maxDeparts);

    const camera = orbitCamera(canvas, 1400);
    const meter = frameMeter();
    let played = 0;
    let startedAt = 0;
    let verdict = 'playing…';
    let verifying = false;
    let drawn = 0;
    let stopped = false;

    const restart = (now: number) => {
        citizens.load(startingAgents(replay));
        played = 0;
        startedAt = now;
    };

    const verify = async () => {
        verifying = true;
        const mismatches = countMismatches(await citizens.read(), replay);
        verdict =
            mismatches === 0
                ? `GPU matches the server for all ${replay.population.toLocaleString()} citizens after ${replay.ticks.toLocaleString()} ticks`
                : `${mismatches.toLocaleString()} of ${replay.population.toLocaleString()} citizens differ from the server`;
        if (!stopped) {
            restart(performance.now());
        }
        verifying = false;
    };

    restart(performance.now());

    const loop = frameLoop(gpu, (frame) => {
        const started = performance.now();
        const elapsedTicks = ((started - startedAt) * speed) / TICK_MS;

        if (!verifying) {
            const due = Math.min(replay.ticks, Math.floor(elapsedTicks));
            if (due - played > MAX_TICKS_PER_FRAME) {
                // The tab was hidden or the machine stalled: slide the clock instead of racing to catch up...
                startedAt = started - ((played + MAX_TICKS_PER_FRAME) * TICK_MS) / speed;
            }
            for (let budget = MAX_TICKS_PER_FRAME; played < due && budget > 0; budget--) {
                citizens.step(decodeTick(replay.view, replay.frames[played], citizens.pendingDeparts).departs);
                played++;
            }
            if (played === replay.ticks) {
                void verify();
            }
        }

        const [width, height] = output.size;
        const alpha = verifying ? 1 : Math.min(1, Math.max(0, elapsedTicks - played));
        citizens.render(frame, camera.viewProjection(width / height), alpha);

        const report = meter.record(started, performance.now());
        if (report) {
            onStats({ citizens: replay.population, drawn, tick: played, ticks: replay.ticks, verdict, ...report });
            setTimeout(() => {
                if (!stopped) {
                    void citizens.drawnCount().then((count) => (drawn = count));
                }
            }, 0);
        }
    });

    return () => {
        stopped = true;
        loop.stop();
        camera.dispose();
        gpu.dispose();
    };
}

async function fetchBytes(url: string): Promise<ArrayBuffer> {
    const response = await fetch(url);
    if (!response.ok) {
        throw new Error(`${url} is missing: run \`cargo run -- sim:export\` first`);
    }
    return response.arrayBuffer();
}

/** Everyone idle at home, as the replay begins. */
function startingAgents(replay: Replay): Uint32Array<ArrayBuffer> {
    const agents = new Uint32Array(replay.population * 4);
    for (let agent = 0; agent < replay.population; agent++) {
        agents[agent * 4 + 1] = replay.homes[agent];
    }
    return agents;
}

function countMismatches(agents: Uint32Array, replay: Replay): number {
    const { state, edge, offset, dest, speed } = replay.final;
    let mismatches = 0;

    for (let agent = 0; agent < replay.population; agent++) {
        const position = agents[agent * 4];
        const trip = agents[agent * 4 + 1];
        const walking = state[agent] === WALKING;

        const agrees =
            trip >>> 24 === state[agent] &&
            (trip & 0xffff) === dest[agent] &&
            (!walking ||
                ((position & 0xffff) === edge[agent] &&
                    position >>> 16 === offset[agent] &&
                    ((trip >>> 16) & 0xff) === speed[agent]));
        if (!agrees) {
            mismatches++;
        }
    }
    return mismatches;
}
