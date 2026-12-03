import { Fragment } from 'react';

import { QUALITIES, type Quality } from '../engine/cityScene';
import type { LiveCity } from '../engine/liveCity';
import { useCityStats } from '../engine/stage';
import { clockTime } from '../support/day';

/**
 * What the renderer says of itself, behind the backtick. It reads every figure the city reports, so
 * it is the one thing on the page drawn afresh twice a second, and only while it is open.
 */
export default function DebugOverlay(props: {
    city: LiveCity | null;
    heldDay: number | null;
    onHold: (day: number | null) => void;
}) {
    const { city, heldDay, onHold } = props;
    const stats = useCityStats();
    if (!stats) {
        return null;
    }

    return (
        <aside className="absolute bottom-20 left-6 w-72 rounded-lg bg-night/85 p-4 font-mono text-xs tabular-nums">
            <dl className="grid grid-cols-[auto_auto] gap-x-4 gap-y-1">
                <dt>status</dt>
                <dd>{stats.status}</dd>
                <dt>tick</dt>
                <dd>
                    {stats.tick.toLocaleString()} (+{stats.buffered} buffered)
                </dd>
                <dt>network</dt>
                <dd>{stats.kbps.toFixed(0)} kbps</dd>
                <dt>walking in view</dt>
                <dd>{stats.drawn.toLocaleString()}</dd>
                <dt>boxes drawn</dt>
                <dd>{stats.boxes.toLocaleString()}</dd>
                <dt>frames / s</dt>
                <dd>{stats.fps.toFixed(1)}</dd>
                <dt>frame p50 / p95</dt>
                <dd>
                    {stats.frameMsP50.toFixed(1)} / {stats.frameMsP95.toFixed(1)} ms
                </dd>
                <dt>main thread p95</dt>
                <dd>{stats.cpuMsP95.toFixed(2)} ms</dd>
                {Object.entries(stats.gpuMs).map(([name, ms]) => (
                    <Fragment key={name}>
                        <dt>gpu · {name}</dt>
                        <dd>{ms.toFixed(2)} ms</dd>
                    </Fragment>
                ))}
            </dl>

            <label className="mt-4 block">
                Quality
                <select
                    className="mt-1 block w-full rounded bg-paper px-2 py-1 text-ink"
                    value={stats.quality}
                    onChange={(event) => city?.setQuality(event.target.value as Quality)}
                >
                    {QUALITIES.map((tier) => (
                        <option key={tier}>{tier}</option>
                    ))}
                </select>
            </label>

            <label className="mt-4 block">
                Time of day: {clockTime(heldDay ?? stats.day)}
                <input
                    className="mt-1 block w-full accent-rose"
                    type="range"
                    min={0}
                    max={1}
                    step={0.002}
                    value={heldDay ?? stats.day}
                    onChange={(event) => onHold(Number(event.target.value))}
                />
            </label>
            <button
                className="mt-2 rounded bg-paper px-2 py-1 text-ink disabled:opacity-40"
                type="button"
                disabled={heldDay === null}
                onClick={() => onHold(null)}
            >
                Follow the city clock
            </button>
        </aside>
    );
}
