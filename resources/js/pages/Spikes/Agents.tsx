import { useEffect, useRef, useState } from 'react';

import type { AgentSpikeStats } from '../../spikes/agents/agents';

const DEFAULT_AGENTS = 1_000_000;
const MAX_AGENTS = 8_000_000;

/** Spike B: how many GPU-stepped, GPU-culled citizens this machine draws per frame. Try `?n=250000`. */
export default function Agents() {
    const canvas = useRef<HTMLCanvasElement>(null);
    const [stats, setStats] = useState<AgentSpikeStats | null>(null);
    const [failure, setFailure] = useState<string | null>(null);

    useEffect(() => {
        let stop: (() => void) | undefined;
        let cancelled = false;

        const requested = Number(new URLSearchParams(window.location.search).get('n'));
        const count = Math.min(MAX_AGENTS, Math.max(1, Math.floor(requested) || DEFAULT_AGENTS));

        import('../../spikes/agents/agents')
            .then(({ runAgentSpike }) => runAgentSpike(canvas.current!, count, setStats))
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
                        <dt>WebGPU</dt>
                        <dd>{failure}</dd>
                    </>
                ) : stats ? (
                    <>
                        <dt>agents stepped</dt>
                        <dd>{stats.agents.toLocaleString()}</dd>
                        <dt>agents drawn</dt>
                        <dd>{stats.visible.toLocaleString()}</dd>
                        <dt>frames / s</dt>
                        <dd>{stats.fps.toFixed(1)}</dd>
                        <dt>frame p50 / p95</dt>
                        <dd>
                            {stats.frameMsP50.toFixed(1)} / {stats.frameMsP95.toFixed(1)} ms
                        </dd>
                        <dt>main thread p95</dt>
                        <dd>{stats.cpuMsP95.toFixed(2)} ms</dd>
                    </>
                ) : (
                    <>
                        <dt>status</dt>
                        <dd>starting…</dd>
                    </>
                )}
            </dl>

            <p className="absolute bottom-4 left-4 font-mono text-[11px] opacity-60">
                drag to pan · alt-drag to orbit · scroll to zoom · ?n= sets the agent count
            </p>
        </div>
    );
}
