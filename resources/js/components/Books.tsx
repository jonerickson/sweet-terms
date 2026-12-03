import { DAYPARTS, isOpen, partsOpen, spanOf } from '../support/day';
import { dough, owed, signed } from '../support/terms';
import type { Books, Day, Part } from '../types';
import { Figures, Stat } from './Figures';
import HourBars, { CHART_WIDTH as WIDTH } from './HourBars';

const INK = 'var(--color-ink)';
const TAKINGS = '#4CA777';
const OUTGOINGS = [
    ['rent', 'Rent', 'var(--color-rose)'],
    ['wages', 'Wages', '#C79A3A'],
    ['costs', 'Stock', '#B9A7D6'],
] as const;

/** What stands out in a lease's books, as plain fact. */
export function Findings({ findings }: { findings: string[] }) {
    return findings.length === 0 ? null : (
        <ul className="space-y-2">
            {findings.map((finding) => (
                <li key={finding} className="rounded-xl border-l-4 border-gold bg-gold/20 py-2.5 pr-4 pl-3 text-sm">
                    {finding}
                </li>
            ))}
        </ul>
    );
}

/** What an ordinary settled day of the last week left, or nothing before the first is settled. */
export function leftADay(books: Books): number | null {
    const settled = books.days.slice(-7).filter((day) => day.net !== 0);
    return settled.length === 0 ? null : Math.round(settled.reduce((sum, day) => sum + day.net, 0) / settled.length);
}

/** The fortnight's money: three figures to hold in the head, then every day of it. */
export function Money({ books }: { books: Books }) {
    const net = books.days.slice(-7).reduce((sum, day) => sum + day.net, 0);
    const settled = books.days.some((day) => day.net !== 0);
    const short = books.break_even !== null && books.days_counted > 0 && books.customers_a_day < books.break_even;

    return (
        <section>
            <Figures className="">
                <Stat airy label="Last 7 days" value={settled ? signed(net) : '—'} tone={net < 0 ? 'bad' : undefined} />
                <Stat
                    airy
                    label="Customers a day"
                    value={books.days_counted > 0 ? books.customers_a_day.toLocaleString() : '—'}
                    note={books.break_even === null ? undefined : `${books.break_even.toLocaleString()} to break even`}
                    tone={short ? 'bad' : undefined}
                />
                <Stat
                    airy
                    label="Rent, of takings"
                    value={books.rent_percent === null ? '—' : `${books.rent_percent}%`}
                />
            </Figures>

            <h4 className="mt-6 text-sm font-medium">The last fortnight</h4>
            {settled ? (
                <Fortnight days={books.days} />
            ) : (
                <p className="mt-1 text-sm text-ink/70">
                    Nothing is settled yet. The first day closes with the rent, and shows here.
                </p>
            )}
        </section>
    );
}

/** Takings above the line, what went out below it, and what was left as a mark on each day. */
function Fortnight({ days }: { days: Day[] }) {
    const height = 150;
    const out = (day: Day) => -(day.rent + day.wages + day.costs);
    const top = Math.max(1, ...days.map((day) => day.takings));
    const bottom = Math.max(1, ...days.map(out));
    const scale = (height - 26) / (top + bottom);
    const zero = 6 + top * scale;
    const slot = WIDTH / days.length;
    const bar = slot - 6;

    return (
        <figure className="mt-2">
            <svg
                viewBox={`0 0 ${WIDTH} ${height}`}
                className="w-full"
                role="img"
                aria-label="Takings and outgoings by day"
            >
                {days.map((day, index) => {
                    const x = index * slot + 3;
                    let below = zero;
                    return (
                        <g key={day.date}>
                            <title>
                                {`${day.date}: took ${dough(day.takings)}, rent ${dough(-day.rent)}, wages ${dough(-day.wages)}, stock ${dough(-day.costs)}, left ${owed(day.net)}`}
                            </title>
                            <rect x={index * slot} y={0} width={slot} height={height} fill="transparent" />
                            {day.takings > 0 && (
                                <rect
                                    x={x}
                                    y={zero - day.takings * scale}
                                    width={bar}
                                    height={day.takings * scale}
                                    rx={2}
                                    fill={TAKINGS}
                                />
                            )}
                            {OUTGOINGS.map(([key, , fill]) => {
                                const tall = -day[key] * scale;
                                const y = below;
                                below += tall;
                                return tall > 0 ? (
                                    <rect
                                        key={key}
                                        x={x}
                                        y={y + 1}
                                        width={bar}
                                        height={Math.max(0, tall - 1)}
                                        fill={fill}
                                    />
                                ) : null;
                            })}
                            {day.net !== 0 && (
                                <rect
                                    x={x - 2}
                                    y={zero - day.net * scale - 1.5}
                                    width={bar + 4}
                                    height={3}
                                    rx={1.5}
                                    fill={INK}
                                />
                            )}
                            {(index === 0 || index === days.length - 1 || index === 7) && (
                                <text
                                    x={x + bar / 2}
                                    y={height - 2}
                                    textAnchor={index === 0 ? 'start' : index === days.length - 1 ? 'end' : 'middle'}
                                    fontSize={9}
                                    fill={INK}
                                    opacity={0.6}
                                >
                                    {index === days.length - 1 ? 'Today' : day.date}
                                </text>
                            )}
                        </g>
                    );
                })}
                <line x1={0} x2={WIDTH} y1={zero} y2={zero} stroke={INK} strokeOpacity={0.35} />
            </svg>
            <figcaption className="mt-1 flex flex-wrap gap-x-3 gap-y-1 text-[0.65rem] text-ink/70">
                <Key fill={TAKINGS}>Takings</Key>
                {OUTGOINGS.map(([key, name, fill]) => (
                    <Key key={key} fill={fill}>
                        {name}
                    </Key>
                ))}
                <Key fill={INK} line>
                    What was left
                </Key>
            </figcaption>
        </figure>
    );
}

function Key({ fill, line, children }: { fill: string; line?: boolean; children: string }) {
    return (
        <span className="inline-flex items-center gap-1">
            <span
                className={`inline-block w-2.5 rounded-sm ${line ? 'h-[3px]' : 'h-2.5'}`}
                style={{ background: fill }}
            />
            {children}
        </span>
    );
}

/**
 * Who passes and who comes in, hour by hour, over the hours the shop keeps. The four parts of the
 * day under the chart are the staffing itself: each says what it earns against its wages, and is
 * pressed to staff it or shut it.
 */
export function OrdinaryDay(props: {
    books: Books;
    colour: string;
    hours: number;
    /** A change of hours is on its way to the server, and another must wait for it. */
    busy?: boolean;
    onStaff: (hours: number) => void;
}) {
    const { books, colour, hours: staffed, busy, onStaff } = props;
    const rows = [
        ['passers', 'Passing the door', INK, 0.4],
        ['customers', 'Coming in', colour, 1],
    ] as const;
    const open = partsOpen(staffed);

    return (
        <figure>
            {books.days_counted > 0 ? (
                rows.map(([key, name, fill, opacity]) => (
                    <div key={key} className="mb-2">
                        <p className="flex justify-between text-xs text-ink/70">
                            <span>{name}</span>
                            <span className="font-mono tabular-nums">
                                {books.parts.reduce((sum, part) => sum + part[key], 0).toLocaleString()} a day
                            </span>
                        </p>
                        <HourBars
                            values={books.hours.map((hour) => hour[key])}
                            label={`${name}, by hour`}
                            height={44}
                            headroom={4}
                            fill={fill}
                            opacity={opacity}
                            staffed={staffed}
                            className="mt-0.5 w-full"
                        />
                    </div>
                ))
            ) : (
                <p className="mb-3 text-sm text-ink/70">
                    The city counts your door by the hour. Once the first full hour is in, it is drawn here.
                </p>
            )}
            <div className="grid grid-cols-4 gap-1.5">
                {DAYPARTS.map((daypart, index) => {
                    const part = books.parts[index];
                    const on = isOpen(staffed, index);
                    const last = on && open === 1;
                    const losing = on && books.days_counted > 0 && part.earns < part.wage;
                    return (
                        <button
                            key={daypart.name}
                            type="button"
                            aria-pressed={on}
                            aria-describedby={last ? 'last-part-open' : undefined}
                            disabled={last}
                            aria-disabled={busy || undefined}
                            title={`${spanOf(daypart)}: ${last ? 'a shop has to open some time' : on ? 'press to shut' : 'press to staff'}`}
                            onClick={() => onStaff(staffed ^ (1 << index))}
                            className={`flex flex-col items-start rounded-lg px-2.5 py-2 text-left text-xs leading-snug whitespace-nowrap transition-colors ${last ? 'cursor-not-allowed' : 'cursor-pointer aria-disabled:cursor-wait'} ${on ? 'bg-ink text-paper' : 'bg-ink/5 text-ink/70 hover:bg-ink/10'}`}
                        >
                            <span className="block text-sm font-medium">{daypart.name}</span>
                            <span className="block opacity-70">{spanOf(daypart)}</span>
                            {on ? (
                                <>
                                    <span
                                        className={`mt-1 block font-mono tabular-nums ${losing ? 'text-[#FF9B8F]' : ''}`}
                                    >
                                        {books.days_counted > 0 ? dough(part.earns) : '—'}
                                    </span>
                                    <span className="block opacity-70">staff {dough(part.wage)}</span>
                                </>
                            ) : (
                                <span className="mt-1 block">Shut</span>
                            )}
                            <span className="block opacity-70">{comeIn(part, on)}</span>
                        </button>
                    );
                })}
            </div>
            <figcaption className="mt-2 text-xs text-ink/60">
                Press a part of the day to staff it or shut it. Each shows what its customers bring in a day after
                stock, the wages against it, and how many of those passing enter
                {books.days_counted > 0
                    ? `, averaged over the last ${books.days_counted === 1 ? 'day' : `${books.days_counted} days`}`
                    : ''}
                .
                {open === 1 && (
                    <span id="last-part-open"> The one part still open stays open: a shop has to open some time.</span>
                )}
            </figcaption>
        </figure>
    );
}

function comeIn(part: Part, open: boolean): string {
    if (part.passers === 0) {
        return '';
    }
    if (!open) {
        return `${part.passers.toLocaleString()} pass`;
    }
    if (part.customers === 0) {
        return 'nobody enters';
    }
    const share = part.customers / part.passers;
    return share >= 0.1
        ? `${Math.min(100, Math.round(share * 100))}% enter`
        : `1 in ${Math.round(1 / share).toLocaleString()} enters`;
}
