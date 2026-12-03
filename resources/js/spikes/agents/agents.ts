import { compute, draw, frameLoop, init, storage, surface } from 'vgpu';

import { focalLength, orbitCamera } from '../../engine/camera';
import { frameMeter } from '../../engine/frameMeter';
import agentShader from '../../shaders/agents/sprites.wgsl';
import groundShader from './ground.wgsl';
import stepShader from './step.wgsl';

export interface AgentSpikeStats {
    agents: number;
    visible: number;
    fps: number;
    frameMsP50: number;
    frameMsP95: number;
    cpuMsP95: number;
}

const WORKGROUP = 256;
const BYTES_PER_AGENT = 16;
const BLOCKS = 64;
const CELL = 1024;

/** Steps and culls `count` agents on the GPU each frame, then draws the survivors with one indirect call. */
export async function runAgentSpike(
    canvas: HTMLCanvasElement,
    count: number,
    onStats: (stats: AgentSpikeStats) => void,
): Promise<() => void> {
    const gpu = await init({ powerPreference: 'high-performance' });
    const output = surface(gpu, canvas, { dpr: [1, 2], clearColor: [0.106, 0.082, 0.188, 1] });

    const agents = storage(gpu, count * BYTES_PER_AGENT);
    agents.write(seedAgents(count));
    const visible = storage(gpu, count * BYTES_PER_AGENT);
    const args = storage(gpu, 16, { access: 'read-write', indirect: true });
    const emptyDraw = new Uint32Array([6, 0, 0, 0]);

    const step = compute(gpu, stepShader, { set: { agents, visible, args } });
    const ground = draw(gpu, { shader: groundShader, vertices: 6 });
    const dots = draw(gpu, { shader: agentShader, vertices: 6, blend: 'premultiplied', set: { visible } });
    await Promise.all([step.compile(), ground.compile(output), dots.compile(output)]);

    const camera = orbitCamera(canvas);
    const meter = frameMeter();
    let visibleCount = 0;
    let readingBack = false;

    const loop = frameLoop(gpu, (frame) => {
        const started = performance.now();
        const [width, height] = output.size;
        const params = {
            viewProj: camera.viewProjection(width / height),
            viewport: [width, height],
            focal: focalLength(height),
            count,
        };

        args.write(emptyDraw);
        step.set({ params });
        ground.set({ params });
        dots.set({ params });

        frame.computePass((pass) => pass.dispatch(step, Math.ceil(count / WORKGROUP)));
        frame.pass(output, (pass) => {
            pass.draw(ground);
            pass.draw(dots, { indirect: args });
        });

        const report = meter.record(started, performance.now());
        if (report) {
            onStats({ agents: count, visible: visibleCount, ...report });
            if (!readingBack) {
                readingBack = true;
                // Deferred so the copy is queued after this frame's compute pass has been submitted...
                setTimeout(() => {
                    void args
                        .read()
                        .then((bytes) => (visibleCount = new Uint32Array(bytes)[1] ?? 0))
                        .finally(() => (readingBack = false));
                }, 0);
            }
        }
    });

    return () => {
        loop.stop();
        camera.dispose();
        gpu.dispose();
    };
}

function seedAgents(count: number): Uint32Array<ArrayBuffer> {
    const data = new Uint32Array(count * 4);
    for (let index = 0; index < count; index++) {
        const column = Math.floor(Math.random() * (BLOCKS + 1));
        const row = Math.floor(Math.random() * (BLOCKS + 1));
        const speed = 1 + (index % 3);

        data[index * 4] = column * CELL;
        data[index * 4 + 1] = row * CELL;
        data[index * 4 + 2] = column | (row << 16);
        data[index * 4 + 3] = speed | (index << 8);
    }
    return data;
}
