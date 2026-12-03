const REPORT_EVERY_MS = 500;

export interface FrameReport {
    fps: number;
    frameMsP50: number;
    frameMsP95: number;
    cpuMsP95: number;
}

/** Collects frame intervals and main-thread time, reporting percentiles twice a second. */
export function frameMeter() {
    let frames: number[] = [];
    let cpu: number[] = [];
    let previous = 0;
    let lastReport = 0;

    return {
        record(started: number, finished: number): FrameReport | null {
            if (previous) {
                frames.push(started - previous);
            }
            previous = started;
            cpu.push(finished - started);

            if (started - lastReport < REPORT_EVERY_MS || frames.length === 0) {
                return null;
            }
            lastReport = started;

            const report = {
                fps: 1000 / (frames.reduce((sum, ms) => sum + ms, 0) / frames.length),
                frameMsP50: percentile(frames, 0.5),
                frameMsP95: percentile(frames, 0.95),
                cpuMsP95: percentile(cpu, 0.95),
            };
            frames = [];
            cpu = [];
            return report;
        },
    };
}

function percentile(samples: number[], fraction: number): number {
    const sorted = [...samples].sort((a, b) => a - b);
    return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * fraction))] ?? 0;
}
