import { Link, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react';

import CityClock from '../components/CityClock';
import DebugOverlay from '../components/DebugOverlay';
import Flash from '../components/Flash';
import ParcelPins from '../components/ParcelPins';
import RustMetrics from '../components/RustMetrics';
import { QUALITIES } from '../engine/cityScene';
import { raiseCurtain, useCity } from '../engine/stage';
import { useAct } from '../support/act';
import { heldDay as dayAskedFor } from '../support/day';
import { SECOND_BATCH, dough, words } from '../support/terms';
import { TRADES, TRADE_COLOURS, errandFor } from '../support/trades';
import type { Shared } from '../types';

/**
 * The city itself, under every page of the game. Inertia keeps this mounted from one page to the
 * next, so the canvas, the socket and the camera carry on while the panels over them change.
 */
export default function CityLayout({ children }: { children: ReactNode }) {
    const page = usePage<Shared>();
    const { player, pins, parcel } = page.props;
    const notice = page.flash.notice;
    const leaving = useAct();
    // The front page is the city's shop window and brings its own lettering.
    const front = page.component === 'Welcome';
    const canvas = useRef<HTMLCanvasElement>(null);
    const city = useCity();
    const [debugging, setDebugging] = useState(false);
    const [measuring, setMeasuring] = useState(false);
    const [heldDay, setHeldDay] = useState<number | null>(null);

    useEffect(() => {
        const query = new URLSearchParams(window.location.search);
        setHeldDay(dayAskedFor(query) ?? null);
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
    // Every page brings the whole city's pins, several hundred of them: sift them once a page, not once a render.
    const shops = useMemo(
        () =>
            (pins ?? []).flatMap((pin) =>
                pin.trade ? [{ parcel: pin.number, door: pin.door, errand: errandFor(pin.trade) }] : [],
            ),
        [pins],
    );
    useEffect(() => {
        city?.showShops(shops);
    }, [city, shops]);
    useEffect(() => {
        city?.pickOut(visiting);
    }, [city, visiting, shops]);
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
        <div className="fixed inset-0 overflow-hidden bg-night text-paper">
            <canvas ref={canvas} aria-hidden className="absolute inset-0 size-full touch-none" />
            {city && pins && <ParcelPins city={city} pins={pins} selected={visiting} />}

            <header hidden={front} className="pointer-events-none absolute top-5 left-6 drop-shadow-lettering">
                <h1 className="font-serif text-3xl italic">Crumbtown</h1>
                <CityClock />
            </header>

            {player && !front && (
                <nav
                    aria-label="The game"
                    className="absolute top-5 right-6 flex items-center gap-1 rounded-full bg-night/90 p-1 pl-4 text-sm shadow-float"
                >
                    <span className="mr-2 font-mono font-medium text-gold tabular-nums" title="Dough in hand">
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
                            <span className="ml-1.5 rounded-full bg-rose px-1.5 py-0.5 font-mono text-[0.65rem] text-paper">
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
                        className="cursor-pointer rounded-full px-3 py-1.5 text-paper/70 hover:text-paper disabled:cursor-default disabled:opacity-50"
                        title={`Signed in as ${player.name}`}
                        disabled={leaving.processing}
                        onClick={() => leaving.act('delete', '/session')}
                    >
                        Sign out
                    </button>
                </nav>
            )}

            {player && !front && player.cash < 0 && (
                <p
                    role="alert"
                    className="absolute top-[4.5rem] right-6 max-w-xs rounded-2xl bg-alarm px-4 py-3 text-sm text-paper shadow-notice"
                >
                    You are in the red. If the books close below zero{' '}
                    {player.days_in_the_red > 0 ? 'again tonight' : 'two nights running'}, the bank steps in: you keep
                    your busiest shop, hand back the rest and start again with {dough(SECOND_BATCH)}.
                </p>
            )}

            <Flash notice={typeof notice === 'string' ? notice : undefined} posted={page.flash} />

            {city && player && !front && (
                <ul
                    aria-label="What the lights in the streets are out to buy"
                    className="absolute bottom-6 left-1/2 flex -translate-x-1/2 items-center gap-4 rounded-full bg-night/90 px-4 py-1.5 text-xs text-paper/85"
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
                    className="absolute bottom-6 left-6 cursor-pointer rounded-full bg-alarm px-4 py-2 text-sm font-medium text-paper shadow-float hover:bg-[#9c1f18]"
                >
                    Find Santa
                </button>
            )}

            {children}

            {measuring && <RustMetrics aside={!front} />}

            {debugging && <DebugOverlay city={city} heldDay={heldDay} onHold={holdDay} />}
        </div>
    );
}

function Tab({ href, current, children }: { href: string; current: boolean; children: ReactNode }) {
    return (
        <Link
            href={href}
            preserveState
            aria-current={current ? 'page' : undefined}
            className={`rounded-full px-3 py-1.5 ${current ? 'bg-paper text-ink' : 'text-paper/70 hover:text-paper'}`}
        >
            {children}
        </Link>
    );
}
