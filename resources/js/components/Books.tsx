import { dough } from '../support/terms';

export interface Day {
    date: string;
    takings: number;
    costs: number;
    wages: number;
    rent: number;
    net: number;
}

export interface Part {
    open: boolean;
    customers: number;
    passers: number;
    earns: number;
    wage: number;
}

export interface Books {
    days: Day[];
    hours: { customers: number; passers: number }[];
    parts: Part[];
    days_counted: number;
    customers_a_day: number;
    break_even: number | null;
    rent_percent: number | null;
    findings: string[];
}

const INK = '#3A2A25';
const TAKINGS = '#4CA777';
const OUTGOINGS = [
    ['rent', 'Rent', '#E0456B'],
    ['wages', 'Wages', '#C79A3A'],
    ['costs', 'Stock', '#B9A7D6'],
] as const;

/** The first hour of each part of the day, in the simulation's order, and how many hours it runs. */
const PART_HOURS = [
    ['Morning', 6, 5],
    ['Midday', 11, 4],
    ['Evening', 15, 6],
    ['Night', 21, 9],
] as const;
/** Charts of the day start at six, so that the night is one run and not two halves. */
const FIRST_HOUR = 6;

const WIDTH = 352;

/** What stands out in a lease's books, as plain fact. */
export function Findings({ findings }: { findings: string[] }) {
    return findings.length === 0 ? null : (
        <ul className="space-y-2">
            {findings.map((finding) => (
                <li
                    key={finding}
                    className="rounded-xl border-l-4 border-[#F2B33D] bg-[#F2B33D]/20 py-2.5 pr-4 pl-3 text-sm"
                >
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

export const signed = (amount: number): string => `${amount < 0 ? '−' : '+'}${dough(Math.abs(amount))}`;

/** The fortnight's money: three figures to hold in the head, then every day of it. */
export function Money({ books }: { books: Books }) {
    const net = books.days.slice(-7).reduce((sum, day) => sum + day.net, 0);
    const settled = books.days.some((day) => day.net !== 0);
    const short = books.break_even !== null && books.days_counted > 0 && books.customers_a_day < books.break_even;

    return (
        <section>
            <div className="grid grid-cols-3 divide-x divide-[#3A2A25]/10 rounded-xl bg-[#3A2A25]/5">
                <Figure label="Last 7 days" value={settled ? signed(net) : '—'} bad={net < 0} />
                <Figure
                    label="Customers a day"
                    value={books.days_counted > 0 ? books.customers_a_day.toLocaleString() : '—'}
                    note={books.break_even === null ? undefined : `${books.break_even.toLocaleString()} to break even`}
                    bad={short}
                />
                <Figure label="Rent, of takings" value={books.rent_percent === null ? '—' : `${books.rent_percent}%`} />
            </div>

            <h4 className="mt-6 text-sm font-medium">The last fortnight</h4>
            {settled ? (
                <Fortnight days={books.days} />
            ) : (
                <p className="mt-1 text-sm text-[#3A2A25]/70">
                    Nothing is settled yet. The first day closes with the rent, and shows here.
                </p>
            )}
        </section>
    );
}

function Figure(props: { label: string; value: string; note?: string; bad?: boolean }) {
    return (
        <div className="px-3 py-3">
            <p className="text-[0.7rem] leading-tight text-[#3A2A25]/60">{props.label}</p>
            <p className={`mt-1.5 font-mono text-lg leading-none tabular-nums ${props.bad ? 'text-[#B3261E]' : ''}`}>
                {props.value}
            </p>
            {props.note && <p className="mt-1.5 text-[0.65rem] leading-tight text-[#3A2A25]/60">{props.note}</p>}
        </div>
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
                                {`${day.date}: took ${dough(day.takings)}, rent ${dough(-day.rent)}, wages ${dough(-day.wages)}, stock ${dough(-day.costs)}, left ${day.net < 0 ? '−' : ''}${dough(Math.abs(day.net))}`}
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
            <figcaption className="mt-1 flex flex-wrap gap-x-3 gap-y-1 text-[0.65rem] text-[#3A2A25]/70">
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
export function OrdinaryDay(props: { books: Books; colour: string; hours: number; onStaff: (hours: number) => void }) {
    const { books, colour, hours: staffed, onStaff } = props;
    const slot = WIDTH / 24;
    const hours = Array.from({ length: 24 }, (_, index) => (index + FIRST_HOUR) % 24);
    const most = {
        passers: Math.max(1, ...books.hours.map((hour) => hour.passers)),
        customers: Math.max(1, ...books.hours.map((hour) => hour.customers)),
    };
    const rows = [
        ['passers', 'Passing the door', INK, 0.4],
        ['customers', 'Coming in', colour, 1],
    ] as const;
    const open = PART_HOURS.filter((_, part) => staffed & (1 << part)).length;
    const height = 44;

    return (
        <figure>
            {books.days_counted > 0 ? (
                rows.map(([key, name, fill, opacity]) => (
                    <div key={key} className="mb-2">
                        <p className="flex justify-between text-xs text-[#3A2A25]/70">
                            <span>{name}</span>
                            <span className="font-mono tabular-nums">
                                {books.parts.reduce((sum, part) => sum + part[key], 0).toLocaleString()} a day
                            </span>
                        </p>
                        <svg
                            viewBox={`0 0 ${WIDTH} ${height}`}
                            className="mt-0.5 w-full"
                            role="img"
                            aria-label={`${name}, by hour`}
                        >
                            {PART_HOURS.map(([part, first, run], index) => (
                                <rect
                                    key={part}
                                    x={((first - FIRST_HOUR + 24) % 24) * slot}
                                    y={0}
                                    width={run * slot - 2}
                                    height={height}
                                    rx={3}
                                    fill={INK}
                                    opacity={staffed & (1 << index) ? 0.07 : 0}
                                />
                            ))}
                            {hours.map((hour, index) => {
                                const tall = (books.hours[hour][key] / most[key]) * (height - 4);
                                return (
                                    <rect
                                        key={hour}
                                        x={index * slot + 1.5}
                                        y={height - tall}
                                        width={slot - 5}
                                        height={tall}
                                        rx={1.5}
                                        fill={fill}
                                        opacity={opacity}
                                    >
                                        <title>{`${clock(hour)}: ${books.hours[hour][key].toLocaleString()}`}</title>
                                    </rect>
                                );
                            })}
                            <line
                                x1={0}
                                x2={WIDTH}
                                y1={height - 0.5}
                                y2={height - 0.5}
                                stroke={INK}
                                strokeOpacity={0.3}
                            />
                        </svg>
                    </div>
                ))
            ) : (
                <p className="mb-3 text-sm text-[#3A2A25]/70">
                    The city counts your door by the hour. Once the first full hour is in, it is drawn here.
                </p>
            )}
            <div className="grid grid-cols-4 gap-1.5">
                {PART_HOURS.map(([name, first, run], index) => {
                    const part = books.parts[index];
                    const on = (staffed & (1 << index)) !== 0;
                    const last = on && open === 1;
                    const losing = on && books.days_counted > 0 && part.earns < part.wage;
                    return (
                        <button
                            key={name}
                            type="button"
                            aria-pressed={on}
                            title={`${span(first, (first + run) % 24)}: ${last ? 'a shop has to open some time' : on ? 'press to shut' : 'press to staff'}`}
                            onClick={() => (last ? undefined : onStaff(staffed ^ (1 << index)))}
                            className={`flex cursor-pointer flex-col items-start rounded-lg px-2.5 py-2 text-left text-xs leading-snug whitespace-nowrap transition-colors ${on ? 'bg-[#3A2A25] text-[#FFF6E9]' : 'bg-[#3A2A25]/5 text-[#3A2A25]/70 hover:bg-[#3A2A25]/10'}`}
                        >
                            <span className="block text-sm font-medium">{name}</span>
                            <span className="block opacity-70">{span(first, (first + run) % 24)}</span>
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
            <figcaption className="mt-2 text-xs text-[#3A2A25]/60">
                Press a part of the day to staff it or shut it. Each shows what its customers bring in a day after
                stock, the wages against it, and how many of those passing enter
                {books.days_counted > 0
                    ? `, averaged over the last ${books.days_counted === 1 ? 'day' : `${books.days_counted} days`}`
                    : ''}
                .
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

/** A run of hours said shortly: "6–11am", "11am–3pm". */
const span = (from: number, to: number): string =>
    from < 12 === to < 12 && from < to ? `${from % 12 || 12}–${clock(to)}` : `${clock(from)}–${clock(to)}`;

const clock = (hour: number): string => `${hour % 12 || 12}${hour < 12 ? 'am' : 'pm'}`;
