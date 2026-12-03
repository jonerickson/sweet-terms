import { Link, router, usePage } from '@inertiajs/react';
import { Fragment, type ReactNode, useEffect, useRef, useState, useSyncExternalStore } from 'react';

import ParcelPins, { type Pin } from '../components/ParcelPins';
import RustMetrics from '../components/RustMetrics';
import { QUALITIES, type Quality } from '../engine/cityScene';
import { backstage, raiseCurtain, stage, subscribe } from '../engine/stage';
import { dough, words } from '../support/terms';
import { TRADES, TRADE_COLOURS, errandFor } from '../support/trades';

interface Shared {
    player: { name: string; cash: number; days_in_the_red: number; urgent: number } | null;
    pins?: Pin[];
    parcel?: { number: number };
    [key: string]: unknown;
}

/**
 * The city itself, under every page of the game. Inertia keeps this mounted from one page to the
 * next, so the canvas, the socket and the camera carry on while the panels over them change.
 */
export default function CityLayout({ children }: { children: ReactNode }) {
    const page = usePage<Shared>();
    const { player, pins, parcel } = page.props;
    const notice = page.flash.notice;
    // The front page is the city's shop window and brings its own lettering.
    const front = page.component === 'Welcome';
    const canvas = useRef<HTMLCanvasElement>(null);
    const { city, stats, failure } = useSyncExternalStore(subscribe, stage, backstage);
    const [debugging, setDebugging] = useState(false);
    const [measuring, setMeasuring] = useState(false);
    const [heldDay, setHeldDay] = useState<number | null>(null);

    useEffect(() => {
        const query = new URLSearchParams(window.location.search);
        if (query.has('day')) {
            setHeldDay(Number(query.get('day')));
        }
        const lower = raiseCurtain(canvas.current!, query, QUALITIES);

        // A page kept for the back button is frozen, and would otherwise hold its socket and its GPU.
        // Coming back to one finds the city stopped, so it starts again from the top.
        const comeBack = (event: PageTransitionEvent) => {
            if (event.persisted) {
                window.location.reload();
            }
        };
        window.addEventListener('pagehide', lower);
        window.addEventListener('pageshow', comeBack);

        return () => {
            window.removeEventListener('pagehide', lower);
            window.removeEventListener('pageshow', comeBack);
            lower();
        };
    }, []);

    useEffect(() => {
        const onKey = (event: KeyboardEvent) => {
            if (event.key === '`') {
                setDebugging((open) => !open);
            }
            // R for Rust, but not while somebody is typing or reloading the page.
            const typing = event.target instanceof HTMLElement && event.target.matches('input, textarea, select');
            if (event.key.toLowerCase() === 'r' && !typing && !event.metaKey && !event.ctrlKey && !event.altKey) {
                setMeasuring((open) => !open);
            }
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, []);

    useEffect(() => {
        city?.showOff(front);
    }, [city, front]);

    const visiting = parcel?.number;
    useEffect(() => {
        city?.showShops(
            (pins ?? []).flatMap((pin) =>
                pin.trade ? [{ parcel: pin.number, door: pin.door, errand: errandFor(pin.trade) }] : [],
            ),
        );
    }, [city, pins]);
    useEffect(() => {
        city?.pickOut(visiting);
    }, [city, visiting, pins]);
    useEffect(() => {
        if (city && visiting !== undefined) {
            city.visit(visiting);
        }
    }, [city, visiting]);

    const holdDay = (day: number | null) => {
        setHeldDay(day);
        city?.setDay(day ?? undefined);
    };

    return (
        <div className="fixed inset-0 overflow-hidden bg-[#1B1530] text-[#FFF6E9]">
            <canvas ref={canvas} aria-hidden className="absolute inset-0 size-full touch-none" />
            {city && pins && <ParcelPins city={city} pins={pins} selected={visiting} />}

            <header
                hidden={front}
                className="pointer-events-none absolute top-5 left-6 drop-shadow-[0_1px_8px_rgba(27,21,48,0.8)]"
            >
                <h1 className="font-serif text-3xl italic">Crumbtown</h1>
                <p className="mt-1 font-mono text-xs tabular-nums" aria-live="polite">
                    {failure
                        ? `Could not open the city: ${failure}`
                        : stats
                          ? `${clockTime(stats.day)} · ${stats.citizens.toLocaleString()} citizens${stats.status === 'live' ? '' : ` · ${stats.status}`}`
                          : 'Opening the city…'}
                </p>
            </header>

            {player && !front && (
                <nav className="absolute top-5 right-6 flex items-center gap-1 rounded-full bg-[#1B1530]/90 p-1 pl-4 text-sm shadow-[0_4px_24px_rgba(27,21,48,0.5)]">
                    <span className="mr-2 font-mono font-medium text-[#F2B33D] tabular-nums" title="Dough in hand">
                        {dough(player.cash)}
                    </span>
                    <Tab href="/city" current={page.url.startsWith('/city')}>
                        City
                    </Tab>
                    <Tab href="/portfolio" current={page.url.startsWith('/portfolio')}>
                        Portfolio
                    </Tab>
                    <Tab href="/inbox" current={page.url.startsWith('/inbox')}>
                        Inbox
                        {player.urgent > 0 && (
                            <span className="ml-1.5 rounded-full bg-[#E0456B] px-1.5 py-0.5 font-mono text-[0.65rem] text-[#FFF6E9]">
                                {player.urgent}
                            </span>
                        )}
                    </Tab>
                    <Tab href="/ladder" current={page.url.startsWith('/ladder')}>
                        Ladder
                    </Tab>
                    <Tab href="/guide" current={page.url.startsWith('/guide')}>
                        How to play
                    </Tab>
                    <button
                        type="button"
                        className="cursor-pointer rounded-full px-3 py-1.5 text-[#FFF6E9]/70 hover:text-[#FFF6E9]"
                        title={`Signed in as ${player.name}`}
                        onClick={() => router.delete('/session')}
                    >
                        Sign out
                    </button>
                </nav>
            )}

            {player && !front && player.cash < 0 && (
                <p
                    role="alert"
                    className="absolute top-[4.5rem] right-6 max-w-xs rounded-2xl bg-[#B3261E] px-4 py-3 text-sm text-[#FFF6E9] shadow-[0_6px_30px_rgba(27,21,48,0.6)]"
                >
                    You are in the red. If the books close below zero{' '}
                    {player.days_in_the_red > 0 ? 'again tonight' : 'two nights running'}, the bank steps in: you keep
                    your busiest shop, hand back the rest and start again with Ð6,000.
                </p>
            )}

            {typeof notice === 'string' && (
                <p
                    key={notice}
                    role="status"
                    className="absolute top-20 left-1/2 -translate-x-1/2 rounded-full bg-[#FFF6E9] px-5 py-2 text-sm font-medium text-[#3A2A25] shadow-[0_6px_30px_rgba(27,21,48,0.6)]"
                >
                    {notice}
                </p>
            )}

            {city && player && !front && (
                <ul
                    aria-label="What the lights in the streets are out to buy"
                    className="absolute bottom-6 left-1/2 flex -translate-x-1/2 items-center gap-4 rounded-full bg-[#1B1530]/90 px-4 py-1.5 text-xs text-[#FFF6E9]/85"
                >
                    {TRADES.map((trade) => (
                        <li key={trade} className="flex items-center gap-1.5">
                            <span className="size-2 rounded-full" style={{ background: TRADE_COLOURS[trade] }} />
                            {words(trade)}
                        </li>
                    ))}
                </ul>
            )}

            {city?.santa && player && !front && (
                <button
                    type="button"
                    onClick={() => city.followSanta()}
                    className="absolute bottom-6 left-6 cursor-pointer rounded-full bg-[#B3261E] px-4 py-2 text-sm font-medium text-[#FFF6E9] shadow-[0_4px_24px_rgba(27,21,48,0.5)] hover:bg-[#9c1f18]"
                >
                    Find Santa
                </button>
            )}

            {children}

            {measuring && <RustMetrics aside={!front} />}

            {debugging && stats && (
                <aside className="absolute bottom-20 left-6 w-72 rounded-lg bg-[#1B1530]/85 p-4 font-mono text-xs tabular-nums">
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
                            className="mt-1 block w-full rounded bg-[#FFF6E9] px-2 py-1 text-[#3A2A25]"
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
                            className="mt-1 block w-full accent-[#E0456B]"
                            type="range"
                            min={0}
                            max={1}
                            step={0.002}
                            value={heldDay ?? stats.day}
                            onChange={(event) => holdDay(Number(event.target.value))}
                        />
                    </label>
                    <button
                        className="mt-2 rounded bg-[#FFF6E9] px-2 py-1 text-[#3A2A25] disabled:opacity-40"
                        type="button"
                        disabled={heldDay === null}
                        onClick={() => holdDay(null)}
                    >
                        Follow the city clock
                    </button>
                </aside>
            )}
        </div>
    );
}

function Tab({ href, current, children }: { href: string; current: boolean; children: ReactNode }) {
    return (
        <Link
            href={href}
            preserveState
            aria-current={current ? 'page' : undefined}
            className={`rounded-full px-3 py-1.5 ${current ? 'bg-[#FFF6E9] text-[#3A2A25]' : 'text-[#FFF6E9]/70 hover:text-[#FFF6E9]'}`}
        >
            {children}
        </Link>
    );
}

/**
 * A sheet of paper down the right of the city, for whatever the page is about. `lead` sits under
 * the title and stays put; `footer` stays at the bottom, for the one thing to do next.
 */
export function Panel(props: {
    title: string;
    kicker?: string;
    lead?: ReactNode;
    footer?: ReactNode;
    children: ReactNode;
}) {
    const { title, kicker, lead, footer, children } = props;

    return (
        <aside className="absolute top-20 right-6 bottom-6 flex w-[31rem] max-w-[calc(100vw-3rem)] flex-col overflow-hidden rounded-2xl bg-[#FFF6E9] text-[#3A2A25] shadow-[0_18px_60px_rgba(27,21,48,0.65)] [contain:layout_paint]">
            <header className="border-b border-[#3A2A25]/10 px-6 pt-5">
                <div className="flex items-start justify-between gap-4">
                    <div className="min-w-0">
                        {kicker && <p className="text-xs font-medium text-[#E0456B]">{kicker}</p>}
                        <h2 className="mt-1.5 font-serif text-[2rem] leading-none italic">{title}</h2>
                    </div>
                    <Link
                        href="/city"
                        preserveState
                        aria-label="Close"
                        className="-mt-1 -mr-2 rounded-full px-2 text-2xl leading-8 text-[#3A2A25]/50 hover:bg-[#3A2A25]/10 hover:text-[#3A2A25]"
                    >
                        ×
                    </Link>
                </div>
                {lead ?? <div className="h-5" />}
            </header>
            <div className="grow overflow-y-auto overscroll-contain px-6 py-5">{children}</div>
            {footer && (
                <footer className="border-t border-[#3A2A25]/10 bg-[#FFF6E9] px-6 py-3.5 shadow-[0_-8px_24px_rgba(58,42,37,0.08)]">
                    {footer}
                </footer>
            )}
        </aside>
    );
}

/** The city's day as a clock face, with midnight at 0 and noon at 0.5. */
export function clockTime(day: number): string {
    const minutes = Math.floor((((day % 1) + 1) % 1) * 24 * 60);
    const hour = Math.floor(minutes / 60);
    return `${hour % 12 || 12}:${String(minutes % 60).padStart(2, '0')} ${hour < 12 ? 'am' : 'pm'}`;
}
