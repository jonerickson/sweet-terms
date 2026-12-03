import { useForm } from '@inertiajs/react';

import { DAYPARTS } from '../support/day';
import { dough, words } from '../support/terms';
import { colourOf } from '../support/trades';
import type { Band, Prospect } from '../types';
import { Row } from './Figures';
import HourBars from './HourBars';

const BANDS: Band[] = ['quiet', 'steady', 'busy', 'heaving'];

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
                {DAYPARTS.map(({ name: part }, index) => {
                    const band = prospect.footfall[index];
                    const level = band ? BANDS.indexOf(band) + 1 : 0;
                    return (
                        <div key={part} className="rounded-xl bg-ink/5 px-2.5 py-2">
                            <p className="text-[0.65rem] text-ink/60">{part}</p>
                            <div className="mt-1.5 flex h-5 items-end gap-0.5" aria-hidden>
                                {BANDS.map((name, bar) => (
                                    <span
                                        key={name}
                                        className="w-2 rounded-sm bg-ink"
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
                                style={{ background: colourOf(trade) }}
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
                <Row plain label="Asking rent">
                    {against === 0
                        ? `The going rate for a ${like}`
                        : `${Math.abs(against)}% ${against > 0 ? 'above' : 'below'} the usual for a ${like}`}
                </Row>
                <Row plain label="Last tenant">
                    {prospect.predecessor
                        ? prospect.predecessor.days >= prospect.predecessor.term
                            ? `Saw out a term of ${prospect.predecessor.term} days`
                            : `Gone after ${prospect.predecessor.days} of ${prospect.predecessor.term} days`
                        : 'Nobody has held it'}
                </Row>
            </dl>

            <div className="mt-4 rounded-xl bg-lilac px-4 py-3 text-sm">
                {prospect.count ? (
                    <Count count={prospect.count} />
                ) : (
                    <p>
                        A surveyor will stand at the door and give you yesterday’s count, hour by hour. It is a count of
                        people passing, not of customers.
                    </p>
                )}
                {survey.errors.survey && <p className="mt-2 text-alarm">{survey.errors.survey}</p>}
                <button
                    type="button"
                    disabled={survey.processing}
                    onClick={() =>
                        survey.post(`/city/parcels/${parcel.id}/survey`, { preserveState: true, preserveScroll: true })
                    }
                    className="mt-3 cursor-pointer rounded-full bg-ink px-4 py-2 font-medium text-paper hover:bg-night disabled:opacity-50"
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
    const total = count.hours.reduce((sum, passers) => sum + passers, 0);

    return (
        <figure>
            <p className="flex justify-between">
                <span>The surveyor’s count, {count.taken}</span>
                <span className="font-mono tabular-nums">{total.toLocaleString()}</span>
            </p>
            <HourBars
                values={count.hours}
                label="People passing, by hour"
                height={64}
                headroom={2}
                opacity={0.75}
                axis
                className="mt-2 w-full"
            />
        </figure>
    );
}
