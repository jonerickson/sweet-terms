import { Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { useCity, useCityStat, useFailure } from '../engine/stage';
import { clockTime } from '../support/day';
import { landlordsByName } from '../support/landlords';
import { MAX_YEARS, capitalised, spelled, words } from '../support/terms';
import { TRADES, TRADE_COLOURS } from '../support/trades';

const GLOW = '0 0 0.35em rgba(242,179,61,0.35), 0 0.04em 0.5em rgba(27,21,48,0.9)';
const delay = (ms: number) => ({ animationDelay: `${ms}ms` });

/** The front door: the live city with the game's name across it and one notice pinned up, to let. */
export default function Welcome() {
    const { player } = usePage<{ player: { name: string } | null }>().props;
    const opened = useCity() !== null;
    const failure = useFailure();
    const time = useCityStat((stats) => clockTime(stats.day));
    const citizens = useCityStat((stats) => stats.citizens);

    return (
        <main className="pointer-events-none absolute inset-0 overflow-hidden">
            <Head title="Sweet Terms">
                <meta
                    name="description"
                    content="A living city shared by the whole company. Every shopfront is to let: strike a better lease than your colleagues."
                />
            </Head>

            <Dusk gone={opened} />
            <div className="absolute inset-0 bg-[linear-gradient(to_top,rgba(27,21,48,0.92),rgba(27,21,48,0.45)_38%,transparent_62%),linear-gradient(to_bottom,rgba(27,21,48,0.7),transparent_20%)]" />

            <p
                className="absolute top-6 left-6 flex items-center gap-2.5 text-sm text-paper/90 drop-shadow-lettering sm:top-8 sm:left-10"
                aria-live="polite"
            >
                {failure ? (
                    `The city could not be shown here: ${failure}`
                ) : time ? (
                    <>
                        <span className="relative flex size-2">
                            <span className="absolute inline-flex size-full animate-ping rounded-full bg-rose opacity-60 motion-reduce:hidden" />
                            <span className="relative size-2 rounded-full bg-rose" />
                        </span>
                        <span className="tabular-nums">{time} in Crumbtown, live</span>
                    </>
                ) : (
                    'Opening the city…'
                )}
            </p>
            {opened && (
                <p className="absolute top-6 right-6 text-sm text-paper/75 drop-shadow-lettering max-sm:hidden sm:top-8 sm:right-10">
                    Drag to wander, scroll to lean in, press R for the engine room
                </p>
            )}

            <div className="absolute inset-x-0 bottom-0 flex flex-col gap-7 p-6 sm:p-10 lg:flex-row lg:items-end lg:justify-between lg:gap-10">
                <div className="min-w-0">
                    <h1
                        className="font-serif text-[clamp(4.5rem,min(16vw,31vh),16rem)] leading-[0.76] tracking-[-0.02em] text-paper italic"
                        style={{ textShadow: GLOW }}
                    >
                        <span className="block motion-safe:animate-rise">Sweet</span>
                        <span className="block pl-[0.62em] motion-safe:animate-rise" style={delay(140)}>
                            Terms
                        </span>
                    </h1>
                    <p
                        className="mt-[clamp(1.25rem,4vh,2.5rem)] max-w-[36ch] text-lg leading-snug text-paper/90 motion-safe:animate-rise sm:text-xl [@media(max-height:560px)]:hidden"
                        style={delay(420)}
                    >
                        One small city, shared by the whole company.{' '}
                        {citizens ? citizens.toLocaleString() : 'A hundred thousand'} citizens want feeding, and every
                        shopfront is to let. Sign a better lease than your colleagues.
                    </p>
                </div>

                <div className="shrink-0 motion-safe:animate-post" style={delay(750)}>
                    <Notice signedInAs={player?.name} />
                </div>
            </div>
        </main>
    );
}

/** The term sheet in a shop window, on the same paper as every panel in the game. */
function Notice({ signedInAs }: { signedInAs?: string }) {
    return (
        <section className="pointer-events-auto w-full rounded-2xl bg-paper text-ink shadow-panel lg:w-[22rem] lg:-rotate-2">
            <div className="px-6 pt-5 max-lg:hidden [@media(max-height:640px)]:hidden">
                <p className="text-xs font-medium text-rose">Crumbtown, every district</p>
                <h2 className="mt-1.5 font-serif text-[2rem] leading-none italic">Shopfronts to let</h2>
                <dl className="mt-4 text-sm">
                    <Clause name="Term">
                        {capitalised(spelled(1))} to {spelled(MAX_YEARS)} years. A year is a real week.
                    </Clause>
                    <Clause name="Rent">By the day, and open to offers.</Clause>
                    <Clause name="Landlords">{landlordsByName()}.</Clause>
                    <Clause name="Suits">
                        <ul className="flex flex-wrap gap-x-3 gap-y-1">
                            {TRADES.map((trade) => (
                                <li key={trade} className="flex items-center gap-1.5">
                                    <span
                                        className="size-2 rounded-full"
                                        style={{ background: TRADE_COLOURS[trade] }}
                                    />
                                    {words(trade)}
                                </li>
                            ))}
                        </ul>
                    </Clause>
                </dl>
            </div>

            <Link
                href={signedInAs ? '/city' : '/login'}
                className="group flex items-center justify-between gap-4 rounded-2xl py-3 pr-4 pl-6 outline-offset-4 focus-visible:outline-2 focus-visible:outline-rose"
            >
                <span>
                    <span className="block font-serif text-[1.75rem] leading-tight italic">
                        {signedInAs ? 'Back to your shops' : 'Sign in to take a lease'}
                    </span>
                    <span className="block text-sm text-ink/70">
                        {signedInAs ? `Signed in as ${signedInAs}` : 'With your work Google account'}
                    </span>
                </span>
                <span className="block motion-safe:animate-stamp" style={delay(1500)}>
                    <Seal />
                </span>
            </Link>
        </section>
    );
}

function Clause({ name, children }: { name: string; children: ReactNode }) {
    return (
        <div className="flex gap-4 border-t border-ink/10 py-2.5">
            <dt className="w-20 shrink-0 text-ink/60">{name}</dt>
            <dd className="min-w-0">{children}</dd>
        </div>
    );
}

/** Wax pressed out unevenly under a seal: a circle whose edge wanders. */
const WAX = Array.from({ length: 48 }, (_, step) => {
    const turn = (step / 48) * 2 * Math.PI;
    const radius = 45 + 2.4 * Math.sin(turn * 5 + 0.6) + 1.6 * Math.sin(turn * 9 + 2.1) + 1.1 * Math.sin(turn * 2);
    return `${(50 + radius * Math.cos(turn)).toFixed(2)},${(50 + radius * Math.sin(turn)).toFixed(2)}`;
}).join(' ');

function Seal() {
    return (
        <svg
            viewBox="0 0 100 100"
            aria-hidden
            className="size-[4.75rem] drop-shadow-[0_5px_7px_rgba(120,25,55,0.45)] transition-transform duration-200 ease-out group-hover:scale-105 group-hover:rotate-6 group-active:scale-90 group-active:duration-75"
        >
            <defs>
                <radialGradient id="wax" cx="36%" cy="30%" r="80%">
                    <stop offset="0" stopColor="#F4829E" />
                    <stop offset="0.45" stopColor="var(--color-rose)" />
                    <stop offset="1" stopColor="#A82A4C" />
                </radialGradient>
            </defs>
            <polygon points={WAX} fill="url(#wax)" stroke="#A82A4C" strokeWidth="0.6" strokeLinejoin="round" />
            <circle cx="50.7" cy="51" r="31" fill="none" stroke="#F7A0B6" strokeWidth="1.2" opacity="0.7" />
            <circle cx="50" cy="50" r="31" fill="#D63E64" stroke="#A82A4C" strokeWidth="1.4" />
            <g fontFamily="'Instrument Serif', serif" fontStyle="italic" fontSize="34" textAnchor="middle">
                <text x="51" y="62.2" fill="#FBB9CA">
                    St
                </text>
                <text x="50" y="61" fill="#8E1F3F">
                    St
                </text>
            </g>
        </svg>
    );
}

/** What stands in for the city until it opens, or where it cannot: dusk over a plain of street lamps. */
function Dusk({ gone }: { gone: boolean }) {
    return (
        <div
            aria-hidden
            className={`absolute inset-0 bg-[linear-gradient(var(--color-night),#2E2148_38%,#6B2F55_56%,#C2546A_62%,var(--color-night)_62.5%)] transition-opacity duration-[2500ms] ${gone ? 'opacity-0' : ''}`}
        >
            <div className="absolute inset-x-[-60%] top-[62%] bottom-[-40%] [perspective:38rem]">
                <div className="size-full origin-top [transform:rotateX(74deg)] [mask-image:linear-gradient(transparent,black_30%)] bg-[radial-gradient(circle,var(--color-gold)_0,transparent_1.6px),radial-gradient(circle,#E05AA8_0,transparent_1.4px),radial-gradient(circle,#8E7CFF_0,transparent_1.4px),linear-gradient(rgba(255,246,233,0.07)_1px,transparent_1px),linear-gradient(90deg,rgba(255,246,233,0.07)_1px,transparent_1px)] bg-[size:22px_22px,58px_46px,74px_62px,66px_66px,66px_66px]" />
            </div>
        </div>
    );
}
