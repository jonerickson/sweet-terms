import { type ReactNode, useEffect, useState } from 'react';

interface Sim {
    tick: number;
    citizens: number;
    walking: number;
    shops: number;
    /** Microseconds to move every citizen and encode the tick: the mean of the last second, the worst of the last minute. */
    step_micros: number;
    worst_micros: number;
    /** Processor cores the whole simulation process kept busy over the last second, where the system will say. */
    cores: number | null;
    memory_bytes: number | null;
    /** Whether the simulation was compiled with optimisation; a debug build's times flatter nobody. */
    optimised: boolean;
    /** Bytes of tick frames, and citizens who set off, in the last second. */
    wire_bytes: number;
    departures: number;
    up_seconds: number;
}

interface Metrics {
    sim: Sim | null;
    watching: number;
}

/** The simulation moves the city ten times a second, so this is what one tick may cost. */
const TICK_MICROS = 100_000;
const HISTORY = 60;
const MANY = new Intl.NumberFormat('en', { notation: 'compact', compactDisplay: 'long', maximumSignificantDigits: 2 });

/**
 * What the Rust simulation says about itself, asked for once a second while this is on screen.
 * `aside` stands it down the left, out of the way of the game's own panels.
 */
export default function RustMetrics({ aside }: { aside: boolean }) {
    const [metrics, setMetrics] = useState<Metrics | null>(null);
    const [steps, setSteps] = useState<number[]>([]);

    useEffect(() => {
        const leaving = new AbortController();
        const ask = () =>
            fetch('/api/world/metrics', { cache: 'no-store', signal: leaving.signal })
                .then((response) => (response.ok ? (response.json() as Promise<Metrics>) : null))
                .then((latest) => {
                    setMetrics(latest ?? { sim: null, watching: 0 });
                    const step = latest?.sim?.step_micros;
                    if (step !== undefined) {
                        setSteps((before) => [...before, step].slice(-HISTORY));
                    }
                })
                .catch(() => undefined);
        void ask();
        const asking = setInterval(ask, 1000);

        return () => {
            clearInterval(asking);
            leaving.abort();
        };
    }, []);

    const sim = metrics?.sim;

    return (
        <aside
            aria-label="The simulation's own figures"
            className={`absolute rounded-2xl bg-night/92 px-6 py-5 text-paper shadow-panel ${
                aside
                    ? 'top-24 left-6 w-[min(25rem,calc(100vw-3rem))]'
                    : 'top-28 left-1/2 w-[min(60rem,calc(100vw-3rem))] -translate-x-1/2'
            }`}
        >
            <h2 className="font-serif text-2xl italic">One thread of Rust runs this whole city</h2>
            <p className="mt-1.5 max-w-[72ch] text-sm leading-snug text-paper/75">
                Every light in the streets is an agent with an errand of its own, routed across the street graph. One
                thread steps all of them at 10 Hz and sends each browser only who set off; the same step function runs
                on your GPU to draw the rest.
            </p>

            {sim ? (
                <>
                    <dl className={`mt-5 grid grid-cols-2 gap-x-6 gap-y-5 ${aside ? '' : 'sm:grid-cols-4'}`}>
                        <Figure value={duration(sim.step_micros)} gold>
                            a tick, to step all {sim.citizens.toLocaleString()} agents: about{' '}
                            {Math.round((sim.step_micros * 1000) / Math.max(1, sim.citizens))} ns each, of a 100 ms
                            budget
                            <Trace steps={steps} />
                        </Figure>
                        <Figure value={sim.cores === null ? 'unknown' : `${(sim.cores * 100).toFixed(1)}%`}>
                            of one core for the whole process, publishing and snapshots included
                        </Figure>
                        <Figure value={MANY.format((sim.citizens * TICK_MICROS) / Math.max(1, sim.step_micros))}>
                            agents it could step in time at this rate, still on one thread
                        </Figure>
                        <Figure value={duration(sim.worst_micros)}>
                            worst tick of the last minute. No garbage collector, so no pauses
                        </Figure>
                        <Figure
                            value={
                                sim.memory_bytes === null ? 'unknown' : `${Math.round(sim.memory_bytes / 2 ** 20)} MB`
                            }
                        >
                            resident memory: the world, every agent and the routing table
                        </Figure>
                        <Figure value={`${((sim.wire_bytes * 8) / 1000).toFixed(1)} kbps`}>
                            to each browser. Only departures cross the wire, about{' '}
                            {Math.round(sim.wire_bytes / 10).toLocaleString()} bytes a tick
                        </Figure>
                        <Figure value={sim.walking.toLocaleString()}>
                            agents walking now, {sim.departures.toLocaleString()} of them set off in the last second
                        </Figure>
                        <Figure value={metrics.watching.toLocaleString()}>
                            {metrics.watching === 1 ? 'socket' : 'sockets'} streaming this city, with{' '}
                            {sim.shops.toLocaleString()} {sim.shops === 1 ? 'shop' : 'shops'} trading in it
                        </Figure>
                    </dl>
                    {!sim.optimised && (
                        <p className="mt-4 text-xs text-gold">
                            This simulation is an unoptimised debug build, so it is slower than it should be. Start it
                            with <code className="font-mono">npm run dev:fast</code> for its real figures.
                        </p>
                    )}
                </>
            ) : (
                <p className="mt-3 text-sm text-paper/75">
                    {metrics
                        ? 'The simulation is not running, so there is nothing to measure.'
                        : 'Asking the simulation…'}
                </p>
            )}
        </aside>
    );
}

function Figure({ value, gold, children }: { value: string; gold?: boolean; children: ReactNode }) {
    return (
        <div className="flex flex-col-reverse justify-end">
            <dt className="mt-1 text-xs leading-snug text-paper/70">{children}</dt>
            <dd
                className={`font-serif text-4xl leading-none whitespace-nowrap italic tabular-nums ${gold ? 'text-gold' : ''}`}
            >
                {value}
            </dd>
        </div>
    );
}

/** The last minute of tick times, drawn from zero so that a flat line means a steady one. */
function Trace({ steps }: { steps: number[] }) {
    if (steps.length < 2) {
        return null;
    }
    // A run of ticks too quick to measure would otherwise be divided by nothing.
    const ceiling = Math.max(...steps) * 1.25 || 1;
    const points = steps
        .map((step, at) => `${HISTORY - steps.length + at},${(20 - (step / ceiling) * 20).toFixed(2)}`)
        .join(' ');

    return (
        <svg viewBox={`0 0 ${HISTORY - 1} 20`} preserveAspectRatio="none" aria-hidden className="mt-2 block h-5 w-full">
            <polyline
                points={points}
                fill="none"
                className="stroke-gold"
                strokeWidth="1.5"
                strokeLinejoin="round"
                vectorEffect="non-scaling-stroke"
            />
        </svg>
    );
}

function duration(micros: number): string {
    return micros < 1000 ? `${Math.round(micros)} µs` : `${(micros / 1000).toFixed(micros < 10_000 ? 2 : 1)} ms`;
}
