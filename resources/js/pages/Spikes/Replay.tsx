import { useEffect, useRef, useState } from 'react';

import type { ReplayStats } from '../../spikes/replay/replay';

/**
 * Plays the replay written by `sim:export` on the GPU and checks the result against the server's.
 * `?speed=20` plays faster, to reach the comparison sooner.
 */
export default function Replay() {
    const canvas = useRef<HTMLCanvasElement>(null);
    const [stats, setStats] = useState<ReplayStats | null>(null);
    const [failure, setFailure] = useState<string | null>(null);

    useEffect(() => {
        let stop: (() => void) | undefined;
        let cancelled = false;

        const requested = Number(new URLSearchParams(window.location.search).get('speed'));
        const speed = Math.min(60, Math.max(1, requested || 1));

        import('../../spikes/replay/replay')
            .then(({ runReplay }) => runReplay(canvas.current!, speed, setStats))
            .then((dispose) => {
                if (cancelled) {
                    return dispose();
                }
                stop = dispose;
            })
            .catch((error: unknown) => setFailure(error instanceof Error ? error.message : String(error)));

        return () => {
            cancelled = true;
            stop?.();
        };
    }, []);

    return (
        <div className="fixed inset-0 bg-[#1B1530] text-[#FFF6E9]">
            <canvas ref={canvas} className="absolute inset-0 size-full touch-none" />

            <dl className="absolute top-4 left-4 grid grid-cols-[auto_auto] gap-x-4 gap-y-1 rounded-lg bg-black/50 px-4 py-3 font-mono text-xs tabular-nums">
                {failure ? (
                    <>
                        <dt>failed</dt>
                        <dd>{failure}</dd>
                    </>
                ) : stats ? (
                    <>
                        <dt>citizens</dt>
                        <dd>{stats.citizens.toLocaleString()}</dd>
                        <dt>walking in view</dt>
                        <dd>{stats.drawn.toLocaleString()}</dd>
                        <dt>tick</dt>
                        <dd>
                            {stats.tick.toLocaleString()} / {stats.ticks.toLocaleString()}
                        </dd>
                        <dt>frames / s</dt>
                        <dd>{stats.fps.toFixed(1)}</dd>
                        <dt>frame p50 / p95</dt>
                        <dd>
                            {stats.frameMsP50.toFixed(1)} / {stats.frameMsP95.toFixed(1)} ms
                        </dd>
                        <dt>main thread p95</dt>
                        <dd>{stats.cpuMsP95.toFixed(2)} ms</dd>
                        <dt>server check</dt>
                        <dd>{stats.verdict}</dd>
                    </>
                ) : (
                    <>
                        <dt>status</dt>
                        <dd>loading the city…</dd>
                    </>
                )}
            </dl>

            <p className="absolute bottom-4 left-4 font-mono text-[11px] opacity-60">
                drag to pan · alt-drag to orbit · scroll to zoom · ?speed= plays faster
            </p>
        </div>
    );
}
