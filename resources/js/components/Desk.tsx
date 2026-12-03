import { Form, useForm } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { useAct } from '../support/act';
import { temperOf } from '../support/landlords';
import { DAYS_PER_YEAR, FIXED_RISE_PERCENT, ROUNDS, type Terms, dough, effectiveRent, words } from '../support/terms';
import type { ParcelProps } from '../types';
import Errors from './Errors';
import { TermsInBrief } from './LeaseTerms';

/** The negotiating table: what the landlord says, and the offer being drawn up against it. */
export function Desk({ parcel, table, asking, offered, offers_left, offended, limits }: ParcelProps) {
    const form = useForm<Terms>({ ...(offered ?? table) });
    const startingOver = useAct();
    const draft = form.data;
    const theirs = effectiveRent(table);
    const mine = effectiveRent(draft);
    const talking = offers_left < ROUNDS;
    const agreed = offered !== null && sameTerms(offered, table);
    const path = `/city/parcels/${parcel.id}`;
    const waiting = form.processing || startingOver.processing;

    return (
        <>
            <section>
                <p className="mb-4 text-sm text-ink/75">
                    <span className="font-serif text-lg text-ink italic">{words(parcel.landlord)}.</span>{' '}
                    {temperOf(parcel.landlord)}
                </p>
                <h3 className="font-serif text-xl italic">
                    {agreed ? 'Agreed' : talking ? `${words(parcel.landlord).split(' ')[0]} says` : 'Asking terms'}
                </h3>
                <TermsInBrief terms={table} />
            </section>

            <section className="mt-8">
                <div className="flex items-baseline justify-between">
                    <h3 className="font-serif text-xl italic">Your offer</h3>
                    <span className="font-mono text-xs text-ink/60 tabular-nums">
                        {offended
                            ? 'not taking your calls'
                            : `${offers_left} ${offers_left === 1 ? 'offer' : 'offers'} left`}
                    </span>
                </div>

                {/* The lease as a cake: one layer for each thing to agree. */}
                <div className="mt-3 overflow-hidden rounded-t-3xl rounded-b-xl border border-ink/15">
                    <Layer
                        shade="#FBE3E8"
                        label="Term"
                        value={`${draft.years} ${draft.years === 1 ? 'year' : 'years'}`}
                    >
                        <Slider
                            value={draft.years}
                            min={1}
                            max={limits.years}
                            onChange={(years) => form.setData('years', years)}
                            label="Term in years"
                        />
                    </Layer>
                    <Layer shade="#F9D9C2" label="Rent" value={`${dough(draft.rent)} / day`}>
                        <Slider
                            value={draft.rent}
                            min={Math.max(5, Math.round((parcel.market_rent * 0.5) / 5) * 5)}
                            max={Math.max(asking.rent, table.rent)}
                            step={5}
                            onChange={(rent) => form.setData('rent', rent)}
                            label="Rent per day"
                        />
                    </Layer>
                    <Layer
                        shade="#FBEFC9"
                        label="Rises"
                        value={draft.escalation === 'fixed' ? `${FIXED_RISE_PERCENT}% a year` : 'With the city'}
                    >
                        <div className="flex gap-2 text-xs">
                            {(['fixed', 'indexed'] as const).map((choice) => (
                                <button
                                    key={choice}
                                    type="button"
                                    aria-pressed={draft.escalation === choice}
                                    onClick={() => form.setData('escalation', choice)}
                                    className={`cursor-pointer rounded-full px-3 py-1 ${draft.escalation === choice ? 'bg-ink text-paper' : 'bg-ink/10'}`}
                                >
                                    {choice === 'fixed' ? `Fixed ${FIXED_RISE_PERCENT}%` : 'City index'}
                                </button>
                            ))}
                        </div>
                    </Layer>
                    <Layer shade="#DDF0E3" label="Free rent" value={`${draft.free_days} days`}>
                        <Slider
                            value={draft.free_days}
                            min={0}
                            max={limits.free_days}
                            onChange={(days) => form.setData('free_days', days)}
                            label="Days of free rent"
                        />
                    </Layer>
                    <Layer shade="#D9EAF5" label="Fit-out" value={dough(draft.allowance)}>
                        <Slider
                            value={draft.allowance}
                            min={0}
                            max={limits.allowance}
                            step={50}
                            onChange={(allowance) => form.setData('allowance', allowance)}
                            label="Fit-out allowance"
                        />
                    </Layer>
                    <Layer
                        shade="var(--color-lilac)"
                        label="Renewal"
                        value={draft.renewal ? 'Option to renew' : 'None'}
                    >
                        <label className="flex cursor-pointer items-center gap-2 text-xs">
                            <input
                                type="checkbox"
                                className="size-4 accent-rose"
                                checked={draft.renewal}
                                onChange={(event) => form.setData('renewal', event.target.checked)}
                            />
                            The same term again, at the rent it ends on
                        </label>
                    </Layer>
                </div>

                <div className="mt-4 flex items-baseline justify-between">
                    <span className="text-sm text-ink/60">Effective rent</span>
                    <span className="font-mono text-2xl font-medium tabular-nums">
                        {dough(mine)}
                        <span className="text-sm text-ink/60"> / day</span>
                    </span>
                </div>
                <p className="text-right font-mono text-xs tabular-nums" aria-live="polite">
                    {mine < theirs ? (
                        <span className="text-leaf">
                            saves {dough((theirs - mine) * draft.years * DAYS_PER_YEAR)} over the term
                        </span>
                    ) : (
                        <span className="text-ink/60">no better than what is on the table</span>
                    )}
                </p>

                <Errors errors={form.errors} />
                <Errors errors={startingOver.errors} />

                <div className="mt-4 flex gap-2">
                    <button
                        type="button"
                        disabled={waiting || offended || offers_left === 0}
                        onClick={() => form.post(`${path}/negotiation`, { preserveState: true, preserveScroll: true })}
                        className="grow cursor-pointer rounded-full bg-ink px-5 py-3 font-medium text-paper hover:bg-[#2a1e1a] disabled:cursor-default disabled:opacity-40"
                    >
                        {offers_left === 0 ? 'That was their last word' : 'Make this offer'}
                    </button>
                    {talking && (
                        <button
                            type="button"
                            disabled={waiting}
                            onClick={() =>
                                startingOver.act('delete', `${path}/negotiation`, undefined, { preserveState: true })
                            }
                            className="cursor-pointer rounded-full border border-ink/25 px-5 py-3 text-sm font-medium hover:bg-ink/5 disabled:cursor-default disabled:opacity-40"
                        >
                            Start over
                        </button>
                    )}
                </div>
            </section>
        </>
    );
}

/** The terms on the table and the pen: always in reach while the street and the deal are read. */
export function SignBar({ parcel, table, deposit }: ParcelProps) {
    return (
        <Form action={`/city/parcels/${parcel.id}/lease`} method="post" options={{ preserveState: true }}>
            {({ processing, errors }) => (
                <>
                    <div className="flex items-center justify-between gap-4">
                        <p className="text-xs leading-snug text-ink/70">
                            <span className="block font-mono text-base text-ink tabular-nums">
                                {dough(effectiveRent(table))}
                                <span className="font-sans text-xs text-ink/60"> a day, all in</span>
                            </span>
                            {table.years} {table.years === 1 ? 'year' : 'years'}, {dough(deposit)} deposit
                        </p>
                        <button
                            type="submit"
                            disabled={processing}
                            className="shrink-0 cursor-pointer rounded-full bg-rose px-6 py-3 font-medium text-paper hover:bg-rose-deep disabled:opacity-50"
                        >
                            Sign the lease
                        </button>
                    </div>
                    {errors.lease && (
                        <p role="alert" className="mt-2 text-sm text-alarm">
                            {errors.lease}
                        </p>
                    )}
                </>
            )}
        </Form>
    );
}

function Layer({
    shade,
    label,
    value,
    children,
}: {
    shade: string;
    label: string;
    value: string;
    children: ReactNode;
}) {
    return (
        <div className="border-b border-ink/10 px-4 py-2.5 last:border-b-0" style={{ background: shade }}>
            <div className="flex items-baseline justify-between text-sm">
                <span className="font-medium">{label}</span>
                <span className="font-mono tabular-nums">{value}</span>
            </div>
            <div className="mt-1.5">{children}</div>
        </div>
    );
}

function Slider(props: {
    value: number;
    min: number;
    max: number;
    step?: number;
    label: string;
    onChange: (value: number) => void;
}) {
    return (
        <input
            type="range"
            aria-label={props.label}
            className="block w-full accent-rose"
            min={props.min}
            max={props.max}
            step={props.step ?? 1}
            value={props.value}
            onChange={(event) => props.onChange(Number(event.target.value))}
        />
    );
}

function sameTerms(a: Terms, b: Terms): boolean {
    return (
        a.years === b.years &&
        a.rent === b.rent &&
        a.escalation === b.escalation &&
        a.free_days === b.free_days &&
        a.allowance === b.allowance &&
        a.renewal === b.renewal
    );
}
