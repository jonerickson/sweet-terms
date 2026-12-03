import { useForm } from '@inertiajs/react';

import { dough, words } from '../support/terms';
import { TRADE_COLOURS, type Trade } from '../support/trades';

type Band = 'quiet' | 'steady' | 'busy' | 'heaving';

export interface Prospect {
    footfall: (Band | null)[];
    rivals: [string, number][];
    rent_against_typical: number;
    predecessor: { days: number; term: number } | null;
    count: { taken: string; hours: number[] } | null;
    fee: number;
}

const BANDS: Band[] = ['quiet', 'steady', 'busy', 'heaving'];
const PARTS = ['Morning', 'Midday', 'Evening', 'Night'];
const FIRST_HOUR = 6;
const WIDTH = 352;

/**
 * What can be learned about a parcel from the street. It says how busy the door is and who else
 * trades nearby; what a shop here would take is left for the player to judge.
 */
export default function ProspectOfTheParcel({
    parcel,
    prospect,
}: {
    parcel: { id: number; tier: string; kind: string };
    prospect: Prospect;
}) {
    const survey = useForm<{ survey?: string }>({});
    const against = prospect.rent_against_typical;
    const like = `${words(parcel.tier)} ${words(parcel.kind)}`.toLowerCase();

    return (
        <section>
            <p className="text-sm font-medium">People passing the door</p>
            <div className="mt-1 grid grid-cols-4 gap-2">
                {PARTS.map((part, index) => {
                    const band = prospect.footfall[index];
                    const level = band ? BANDS.indexOf(band) + 1 : 0;
                    return (
                        <div key={part} className="rounded-xl bg-[#3A2A25]/5 px-2.5 py-2">
                            <p className="text-[0.65rem] text-[#3A2A25]/60">{part}</p>
                            <div className="mt-1.5 flex h-5 items-end gap-0.5" aria-hidden>
                                {BANDS.map((name, bar) => (
                                    <span
                                        key={name}
                                        className="w-2 rounded-sm bg-[#3A2A25]"
                                        style={{ height: `${(bar + 1) * 25}%`, opacity: bar < level ? 0.85 : 0.12 }}
                                    />
                                ))}
                            </div>
                            <p className="mt-1 text-sm font-medium">{band ? words(band) : 'Not counted'}</p>
                        </div>
                    );
                })}
            </div>

            <p className="mt-5 text-sm font-medium">Trading within six blocks</p>
            {prospect.rivals.length > 0 ? (
                <ul className="mt-1 flex flex-wrap gap-x-4 gap-y-1 text-sm">
                    {prospect.rivals.map(([trade, count]) => (
                        <li key={trade} className="inline-flex items-center gap-1.5">
                            <span
                                className="inline-block size-2.5 rounded-full"
                                style={{ background: TRADE_COLOURS[trade as Trade] }}
                            />
                            <span className="font-mono tabular-nums">{count}</span>
                            {plural(words(trade).toLowerCase(), count)}
                        </li>
                    ))}
                </ul>
            ) : (
                <p className="mt-1 text-sm">Nobody. Either nobody has thought of it, or nobody lasted.</p>
            )}

            <dl className="mt-4 grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
                <dt className="text-[#3A2A25]/60">Asking rent</dt>
                <dd className="text-right">
                    {against === 0
                        ? `The going rate for a ${like}`
                        : `${Math.abs(against)}% ${against > 0 ? 'above' : 'below'} the usual for a ${like}`}
                </dd>
                <dt className="text-[#3A2A25]/60">Last tenant</dt>
                <dd className="text-right">
                    {prospect.predecessor
                        ? prospect.predecessor.days >= prospect.predecessor.term
                            ? `Saw out a term of ${prospect.predecessor.term} days`
                            : `Gone after ${prospect.predecessor.days} of ${prospect.predecessor.term} days`
                        : 'Nobody has held it'}
                </dd>
            </dl>

            <div className="mt-4 rounded-xl bg-[#E6DDF3] px-4 py-3 text-sm">
                {prospect.count ? (
                    <Count count={prospect.count} />
                ) : (
                    <p>
                        A surveyor will stand at the door and give you yesterday’s count, hour by hour. It is a count of
                        people passing, not of customers.
                    </p>
                )}
                {survey.errors.survey && <p className="mt-2 text-[#B3261E]">{survey.errors.survey}</p>}
                <button
                    type="button"
                    disabled={survey.processing}
                    onClick={() =>
                        survey.post(`/city/parcels/${parcel.id}/survey`, { preserveState: true, preserveScroll: true })
                    }
                    className="mt-3 cursor-pointer rounded-full bg-[#3A2A25] px-4 py-2 font-medium text-[#FFF6E9] hover:bg-[#1B1530] disabled:opacity-50"
                >
                    {prospect.count ? 'Count again' : 'Commission a count'} · {dough(prospect.fee)}
                </button>
            </div>
        </section>
    );
}

const plural = (noun: string, count: number): string =>
    count === 1 ? noun : noun.endsWith('y') ? `${noun.slice(0, -1)}ies` : `${noun}s`;

function Count({ count }: { count: NonNullable<Prospect['count']> }) {
    const height = 64;
    const slot = WIDTH / 24;
    const most = Math.max(1, ...count.hours);
    const hours = Array.from({ length: 24 }, (_, index) => (index + FIRST_HOUR) % 24);
    const total = count.hours.reduce((sum, passers) => sum + passers, 0);

    return (
        <figure>
            <p className="flex justify-between">
                <span>The surveyor’s count, {count.taken}</span>
                <span className="font-mono tabular-nums">{total.toLocaleString()}</span>
            </p>
            <svg
                viewBox={`0 0 ${WIDTH} ${height + 12}`}
                className="mt-2 w-full"
                role="img"
                aria-label="People passing, by hour"
            >
                {hours.map((hour, index) => {
                    const tall = (count.hours[hour] / most) * (height - 2);
                    return (
                        <g key={hour}>
                            <rect
                                x={index * slot + 1.5}
                                y={height - tall}
                                width={slot - 5}
                                height={tall}
                                rx={1.5}
                                fill="#3A2A25"
                                opacity={0.75}
                            >
                                <title>{`${hour % 12 || 12} ${hour < 12 ? 'am' : 'pm'}: ${count.hours[hour].toLocaleString()}`}</title>
                            </rect>
                            {hour % 6 === 0 && (
                                <text x={index * slot + 1.5} y={height + 10} fontSize={9} fill="#3A2A25" opacity={0.6}>
                                    {hour === 0
                                        ? 'midnight'
                                        : hour === 12
                                          ? 'noon'
                                          : `${hour % 12} ${hour < 12 ? 'am' : 'pm'}`}
                                </text>
                            )}
                        </g>
                    );
                })}
                <line x1={0} x2={WIDTH} y1={height + 0.5} y2={height + 0.5} stroke="#3A2A25" strokeOpacity={0.3} />
            </svg>
        </figure>
    );
}
