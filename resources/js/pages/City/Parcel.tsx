import { Form, router, useForm } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';

import { type Books, Findings, Money, OrdinaryDay, leftADay, signed } from '../../components/Books';
import ProspectOfTheParcel, { type Prospect } from '../../components/Prospect';
import { stage } from '../../engine/stage';

import CityLayout, { Panel } from '../../layouts/CityLayout';
import { DAYS_PER_YEAR, type Terms, dough, effectiveRent, rentOn, words } from '../../support/terms';
import { TRADE_COLOURS, type Trade } from '../../support/trades';

interface Lease {
    terms: Terms;
    deposit: number;
    starts_at: string;
    ends_at: string;
    renew_by: string | null;
    renewed_at: string | null;
}

interface Shop {
    concept: string;
    price: string;
    visits: number;
    served: number;
    /** One bit each for morning, midday, evening and night. */
    hours: number;
}

const DAYPARTS = [
    ['Morning', '6 to 11'],
    ['Midday', '11 to 3'],
    ['Evening', '3 to 9'],
    ['Night', '9 to 6'],
] as const;

const CONCEPTS = [
    ['bakery', 'Bakery', 'Mornings'],
    ['lunch_counter', 'Lunch counter', 'Midday'],
    ['boutique', 'Boutique', 'Afternoons'],
    ['night_spot', 'Night spot', 'After dark'],
    ['corner_grocer', 'Corner grocer', 'All day, gently'],
] as const;

const PRICES = [
    ['bargain', 'Bargain', 'Everyone comes; each spends little'],
    ['everyday', 'Everyday', 'The middle of the road'],
    ['fancy', 'Fancy', 'Few can afford it; those who can spend well'],
] as const;

interface Props {
    parcel: { id: number; number: number; tier: string; kind: string; landlord: string; market_rent: number };
    holding: 'free' | 'mine' | 'taken';
    tenant: string | null;
    lease: Lease | null;
    /** A tenant's own figures; nobody else's. */
    books: Books | null;
    /** What anyone may learn of a parcel that is to let. */
    prospect: Prospect | null;
    /** Whether shops can trade from this kind of parcel yet. */
    lettable: boolean;
    shop: Shop | null;
    /** What the customers served since the last settlement are worth, before costs. */
    takings_so_far: number | null;
    fit_out: number;
    stock_percent: number;
    /** What it costs to staff this shop for one part of one day. */
    wage: number;
    /** What the landlord will sign as things stand. */
    table: Terms;
    effective_rent: number;
    asking: Terms;
    offered: Terms | null;
    offers_left: number;
    offended: boolean;
    deposit: number;
    limits: { years: number; free_days: number; allowance: number };
}

const TEMPERS: Record<string, string> = {
    nana_dolce: 'Wants a tenant who stays. Generous with a fit-out, and softens quickly.',
    barb_granite: 'Never below market, hates giving anything away, and takes a low offer personally.',
    skip_fairweather: 'Will take less to keep his options open: short terms, no renewals. Moody.',
};

type Leaf = 'trade' | 'books' | 'lease' | 'street' | 'deal';

const LEAVES: Record<Props['holding'], [Leaf, string][]> = {
    mine: [
        ['trade', 'Trade'],
        ['books', 'Books'],
        ['lease', 'Lease'],
    ],
    free: [
        ['street', 'The street'],
        ['deal', 'The deal'],
    ],
    taken: [],
};

/**
 * A parcel's file. The head says where things stand in three figures, the leaves under it keep
 * running the shop, reading its books and minding the lease apart, and the foot holds whatever
 * moves money next.
 */
export default function Parcel(props: Props) {
    const { parcel, holding, tenant, lease, shop, books, prospect } = props;
    const leaves = holding === 'free' && !props.lettable ? [] : LEAVES[holding];
    // The page stays mounted from one parcel to the next, so the leaf chosen belongs to a parcel.
    const [chosen, setChosen] = useState<{ file: string; leaf: Leaf }>();
    const file = `${parcel.id}:${holding}`;
    const leaf = chosen?.file === file ? chosen.leaf : leaves[0]?.[0];
    const colour = shop ? TRADE_COLOURS[shop.concept as Trade] : '#3A2A25';

    return (
        <Panel
            kicker={`№ ${parcel.number}, ${words(parcel.tier).toLowerCase()}`}
            title={shop ? words(shop.concept) : words(parcel.kind)}
            lead={
                <>
                    <p className="mt-1.5 text-sm text-[#3A2A25]/70">
                        {holding === 'mine'
                            ? `Your ${words(parcel.kind).toLowerCase()}, let by ${words(parcel.landlord)}`
                            : holding === 'taken'
                              ? `Leased to ${tenant}`
                              : `To let by ${words(parcel.landlord)}`}
                    </p>
                    <Standing {...props} />
                    {leaves.length > 0 ? (
                        <div role="tablist" className="mt-4 flex gap-6">
                            {leaves.map(([key, name]) => (
                                <button
                                    key={key}
                                    type="button"
                                    role="tab"
                                    aria-selected={leaf === key}
                                    onClick={() => setChosen({ file, leaf: key })}
                                    className={`-mb-px cursor-pointer border-b-2 pb-2.5 text-sm font-medium ${leaf === key ? 'border-[#E0456B] text-[#3A2A25]' : 'border-transparent text-[#3A2A25]/50 hover:text-[#3A2A25]'}`}
                                >
                                    {name}
                                </button>
                            ))}
                        </div>
                    ) : (
                        <div className="h-5" />
                    )}
                </>
            }
            footer={
                holding === 'free' && props.lettable ? (
                    <SignBar {...props} />
                ) : shop ? (
                    <Pulse parcel={parcel.number} colour={colour} />
                ) : undefined
            }
        >
            {holding === 'taken' && <p className="text-sm">It comes back on the market when their term runs out.</p>}
            {holding === 'free' && !props.lettable && (
                <p className="text-sm">
                    Offices, warehouses and yards are let from a later season. For now they are only to look at.
                </p>
            )}

            {leaf === 'trade' && (shop ? <Trading {...props} shop={shop} colour={colour} /> : <FitOut {...props} />)}
            {leaf === 'books' && books && <Money books={books} />}
            {leaf === 'lease' && lease && <Held lease={lease} parcel={parcel} />}
            {leaf === 'street' && prospect && <ProspectOfTheParcel parcel={parcel} prospect={prospect} />}
            {/* Remounting on a new answer puts the landlord's latest terms into the editor. */}
            {leaf === 'deal' && <Desk key={`${parcel.id}:${props.offers_left}`} {...props} />}
        </Panel>
    );
}

Parcel.layout = (page: ReactNode) => <CityLayout>{page}</CityLayout>;

/** Where things stand, in three figures: the first thing read, and often the only one. */
function Standing({ parcel, holding, lease, books, shop, prospect, table, deposit, lettable }: Props) {
    if (holding === 'mine' && lease && books) {
        const day = Math.max(0, Math.floor((Date.now() - Date.parse(lease.starts_at)) / 86_400_000));
        const daysLeft = Math.max(0, Math.ceil((Date.parse(lease.ends_at) - Date.now()) / 86_400_000));
        const left = leftADay(books);
        return (
            <Figures>
                <Stat
                    label="Rent today"
                    value={day < lease.terms.free_days ? 'Free' : dough(rentOn(lease.terms, day))}
                />
                <Stat
                    label={shop ? 'Left a day' : 'Costing a day'}
                    value={left === null ? '—' : signed(left)}
                    tone={left === null ? undefined : left < 0 ? 'bad' : 'good'}
                />
                <Stat label="Lease runs" value={`${daysLeft} ${daysLeft === 1 ? 'day' : 'days'}`} />
            </Figures>
        );
    }
    if (holding === 'free' && lettable) {
        const against = prospect?.rent_against_typical ?? 0;
        return (
            <Figures>
                <Stat label="On the table" value={dough(table.rent)} unit="a day" />
                <Stat
                    label="Against the usual"
                    value={against === 0 ? 'Level' : `${against > 0 ? '+' : '−'}${Math.abs(against)}%`}
                    tone={against > 0 ? 'bad' : against < 0 ? 'good' : undefined}
                />
                <Stat label="Deposit" value={dough(deposit)} />
            </Figures>
        );
    }
    return (
        <Figures>
            <Stat label="Going rate" value={dough(parcel.market_rent)} unit="a day" />
        </Figures>
    );
}

function Figures({ children }: { children: ReactNode }) {
    return <dl className="mt-4 grid grid-cols-3 divide-x divide-[#3A2A25]/10 rounded-xl bg-[#3A2A25]/5">{children}</dl>;
}

function Stat(props: { label: string; value: string; unit?: string; tone?: 'good' | 'bad' }) {
    const tone = props.tone === 'bad' ? 'text-[#B3261E]' : props.tone === 'good' ? 'text-[#2E7D4F]' : '';
    return (
        <div className="px-3 py-2.5">
            <dt className="text-[0.7rem] text-[#3A2A25]/60">{props.label}</dt>
            <dd className={`mt-1 font-mono text-lg leading-none tabular-nums ${tone}`}>
                {props.value}
                {props.unit && <span className="ml-1 font-sans text-[0.7rem] text-[#3A2A25]/60">{props.unit}</span>}
            </dd>
        </div>
    );
}

/** The city's custom at this door just now: the same thing the lights in the street are showing. */
function Pulse({ parcel, colour }: { parcel: number; colour: string }) {
    const now = useCustom(parcel);

    return (
        <p className="flex items-center gap-2.5 text-sm">
            <span className="relative flex size-2.5">
                {now !== undefined && now > 0 && (
                    <span
                        className="absolute inline-flex size-full animate-ping rounded-full opacity-60 motion-reduce:hidden"
                        style={{ background: colour }}
                    />
                )}
                <span className="relative inline-flex size-2.5 rounded-full" style={{ background: colour }} />
            </span>
            {now === undefined ? (
                <span className="text-[#3A2A25]/60">Waiting for the city…</span>
            ) : (
                <>
                    <span className="font-mono text-base tabular-nums">{Math.round(now).toLocaleString()}</span>
                    <span className="text-[#3A2A25]/70">
                        {Math.round(now) === 1 ? 'customer' : 'customers'} a minute, right now
                    </span>
                </>
            )}
        </p>
    );
}

/** The terms on the table and the pen: always in reach while the street and the deal are read. */
function SignBar({ parcel, table, deposit }: Props) {
    return (
        <Form action={`/city/parcels/${parcel.id}/lease`} method="post" options={{ preserveState: true }}>
            {({ processing, errors }) => (
                <>
                    <div className="flex items-center justify-between gap-4">
                        <p className="text-xs leading-snug text-[#3A2A25]/70">
                            <span className="block font-mono text-base text-[#3A2A25] tabular-nums">
                                {dough(effectiveRent(table))}
                                <span className="font-sans text-xs text-[#3A2A25]/60"> a day, all in</span>
                            </span>
                            {table.years} {table.years === 1 ? 'year' : 'years'}, {dough(deposit)} deposit
                        </p>
                        <button
                            type="submit"
                            disabled={processing}
                            className="shrink-0 cursor-pointer rounded-full bg-[#E0456B] px-6 py-3 font-medium text-[#FFF6E9] hover:bg-[#c93a5e] disabled:opacity-50"
                        >
                            Sign the lease
                        </button>
                    </div>
                    {errors.lease && <p className="mt-2 text-sm text-[#B3261E]">{errors.lease}</p>}
                </>
            )}
        </Form>
    );
}

function Held({ lease, parcel }: { lease: Lease; parcel: Props['parcel'] }) {
    const renewal = useForm({});
    const open = lease.renew_by !== null && Date.parse(lease.renew_by) > Date.now();
    const [start, end] = [Date.parse(lease.starts_at), Date.parse(lease.ends_at)];
    const term = Math.max(1, end - start);
    const along = (moment: number) => `${Math.min(100, Math.max(0, ((moment - start) / term) * 100))}%`;
    const day = Math.max(0, Math.floor((Date.now() - start) / 86_400_000));
    const years = Array.from({ length: Math.max(0, lease.terms.years - 1) }, (_, year) => year + 1);

    return (
        <section>
            <Summary terms={lease.terms} />

            <div className="mt-6" aria-hidden>
                <div className="relative h-2.5 rounded-full bg-[#3A2A25]/10">
                    <div
                        className="absolute inset-y-0 left-0 rounded-full bg-[#3A2A25]"
                        style={{ width: along(Date.now()) }}
                    />
                    {years.map((year) => (
                        <span
                            key={year}
                            className="absolute inset-y-0 w-0.5 bg-[#FFF6E9]"
                            style={{ left: along(start + year * DAYS_PER_YEAR * 86_400_000) }}
                        />
                    ))}
                    {lease.renew_by && !lease.renewed_at && (
                        <span
                            className="absolute -top-1 size-4.5 -translate-x-1/2 rounded-full border-2 border-[#FFF6E9] bg-[#8E7CFF]"
                            style={{ left: along(Date.parse(lease.renew_by)) }}
                        />
                    )}
                </div>
                <div className="mt-1.5 flex justify-between text-xs text-[#3A2A25]/60">
                    <span>Signed {shortDate(start)}</span>
                    <span>
                        {lease.renewed_at ? 'Renews' : 'Ends'} {shortDate(end)}
                    </span>
                </div>
            </div>

            <dl className="mt-5 grid grid-cols-2 gap-y-2 text-sm">
                <dt className="text-[#3A2A25]/60">Day of the term</dt>
                <dd className="text-right font-mono tabular-nums">
                    {day + 1} of {lease.terms.years * DAYS_PER_YEAR}
                </dd>
                <dt className="text-[#3A2A25]/60">Rent today</dt>
                <dd className="text-right font-mono tabular-nums">
                    {day < lease.terms.free_days ? 'Free' : dough(rentOn(lease.terms, day))}
                </dd>
                <dt className="text-[#3A2A25]/60">Rent in the last year</dt>
                <dd className="text-right font-mono tabular-nums">
                    {dough(rentOn(lease.terms, lease.terms.years * DAYS_PER_YEAR - 1))}
                </dd>
                <dt className="text-[#3A2A25]/60">Deposit held</dt>
                <dd className="text-right font-mono tabular-nums">{dough(lease.deposit)}</dd>
            </dl>

            {lease.renewed_at ? (
                <p className="mt-5 rounded-xl bg-[#E6DDF3] px-4 py-3 text-sm">
                    Renewed. When this term runs out another begins, at{' '}
                    {dough(rentOn(lease.terms, lease.terms.years * DAYS_PER_YEAR - 1))} a day.
                </p>
            ) : (
                lease.renew_by && (
                    <div className="mt-5 rounded-xl bg-[#E6DDF3] px-4 py-3 text-sm">
                        {open ? (
                            <>
                                <p>
                                    Your option to renew is open until{' '}
                                    {new Date(lease.renew_by).toLocaleString([], {
                                        weekday: 'long',
                                        hour: 'numeric',
                                        minute: '2-digit',
                                    })}
                                    , the violet mark above. Miss it and the parcel goes back on the market.
                                </p>
                                <button
                                    type="button"
                                    disabled={renewal.processing}
                                    onClick={() =>
                                        renewal.post(`/city/parcels/${parcel.id}/renewal`, { preserveState: true })
                                    }
                                    className="mt-3 cursor-pointer rounded-full bg-[#3A2A25] px-4 py-2 font-medium text-[#FFF6E9] hover:bg-[#1B1530] disabled:opacity-50"
                                >
                                    Take up the option
                                </button>
                            </>
                        ) : (
                            <p>The option to renew has lapsed. This lease ends with its term.</p>
                        )}
                    </div>
                )
            )}

            <Landlord parcel={parcel} />
            <p className="mt-4 text-xs text-[#3A2A25]/60">
                Rent is collected once a real day. A lease year passes every {DAYS_PER_YEAR} days.
            </p>
        </section>
    );
}

const shortDate = (moment: number): string =>
    new Date(moment).toLocaleDateString([], { month: 'short', day: 'numeric' });

function Landlord({ parcel }: { parcel: Props['parcel'] }) {
    return (
        <div className="mt-6 border-t border-[#3A2A25]/10 pt-4">
            <p className="font-serif text-xl italic">{words(parcel.landlord)}</p>
            <p className="mt-1 text-sm text-[#3A2A25]/75">{TEMPERS[parcel.landlord]}</p>
        </div>
    );
}

function FitOut({ parcel, fit_out, books }: Props) {
    const form = useForm({ concept: 'bakery', price: 'everyday' });

    return (
        <section>
            {books && <Findings findings={books.findings} />}
            <h3 className="mt-5 font-serif text-xl italic">Open a shop</h3>
            <p className="mt-1 text-sm text-[#3A2A25]/75">
                Pick what to sell by who walks past and when, and by what your neighbours already sell.
            </p>
            <div className="mt-3 grid grid-cols-2 gap-2">
                {CONCEPTS.map(([key, name, peak]) => (
                    <Choice key={key} chosen={form.data.concept === key} onChoose={() => form.setData('concept', key)}>
                        <span className="flex items-center gap-1.5 font-medium">
                            <span className="size-2 rounded-full" style={{ background: TRADE_COLOURS[key] }} />
                            {name}
                        </span>
                        <span className="block text-xs opacity-70">{peak}</span>
                    </Choice>
                ))}
            </div>
            <PriceDial price={form.data.price} onChoose={(price) => form.setData('price', price)} />
            {Object.values(form.errors).map((message) => (
                <p key={message} className="mt-2 text-sm text-[#B3261E]">
                    {message}
                </p>
            ))}
            <button
                type="button"
                disabled={form.processing}
                onClick={() => form.post(`/city/parcels/${parcel.id}/shop`, { preserveState: true })}
                className="mt-5 w-full cursor-pointer rounded-full bg-[#E0456B] px-5 py-3 font-medium text-[#FFF6E9] hover:bg-[#c93a5e] disabled:opacity-50"
            >
                Fit out and open for {dough(fit_out)}
            </button>
        </section>
    );
}

/** Running the shop: what stands out, the till since it was last emptied, and the two dials. */
function Trading(props: Props & { shop: Shop; colour: string }) {
    const { parcel, shop, takings_so_far, stock_percent, wage, books, colour } = props;
    const gross = takings_so_far ?? 0;
    const open = DAYPARTS.filter((_, part) => shop.hours & (1 << part)).length;
    const stock = Math.floor((gross * stock_percent) / 100);
    const retune = (price: string, hours: number) =>
        router.put(`/city/parcels/${parcel.id}/shop`, { price, hours }, { preserveState: true, preserveScroll: true });

    return (
        <section>
            {books && <Findings findings={books.findings} />}

            <h3 className={`${books && books.findings.length > 0 ? 'mt-6' : ''} text-sm font-medium`}>
                In the till since it was last banked
            </h3>
            <div className="mt-2 flex items-end justify-between gap-4">
                <p className="font-mono text-3xl leading-none tabular-nums">{dough(gross)}</p>
                <p className="text-right text-xs leading-snug text-[#3A2A25]/60">
                    from {shop.visits.toLocaleString()} customers
                    <br />
                    {shop.served.toLocaleString()} served since opening
                </p>
            </div>
            <dl className="mt-3 grid grid-cols-[1fr_auto] gap-y-1 border-t border-[#3A2A25]/10 pt-3 text-sm">
                <dt className="text-[#3A2A25]/60">Stock, {stock_percent}% of takings</dt>
                <dd className="text-right font-mono tabular-nums">−{dough(stock)}</dd>
                <dt className="text-[#3A2A25]/60">
                    Wages for {open} {open === 1 ? 'part' : 'parts'} of the day
                </dt>
                <dd className="text-right font-mono tabular-nums">−{dough(wage * open)}</dd>
            </dl>

            <h3 className="mt-7 text-sm font-medium">An ordinary day at your door</h3>
            <div className="mt-2">
                {books && (
                    <OrdinaryDay
                        books={books}
                        colour={colour}
                        hours={shop.hours}
                        onStaff={(hours) => retune(shop.price, hours)}
                    />
                )}
            </div>

            <h3 className="mt-7 text-sm font-medium">Price</h3>
            <PriceDial price={shop.price} onChoose={(price) => retune(price, shop.hours)} />
            {books?.break_even != null && (
                <p className="mt-2 text-xs text-[#3A2A25]/60">
                    At this price and these hours it takes {books.break_even.toLocaleString()} customers a day to cover
                    rent and wages
                    {books.days_counted > 0 && `; you are getting ${books.customers_a_day.toLocaleString()}`}.
                </p>
            )}

            <p className="mt-6 border-t border-[#3A2A25]/10 pt-3 text-xs text-[#3A2A25]/60">
                The till is banked with the rent once a day, and the day’s wages go out with it. Changing price or hours
                is free and the city notices within seconds.
            </p>
            <ShutShop parcel={parcel.id} />
        </section>
    );
}

/** How many customers a minute the city is sending a parcel's shop just now, once the city is running. */
function useCustom(parcel: number): number | undefined {
    const [rate, setRate] = useState<number>();
    useEffect(() => {
        const read = () => setRate(stage().city?.customersAMinute(parcel));
        read();
        const timer = setInterval(read, 1000);
        return () => clearInterval(timer);
    }, [parcel]);
    return rate;
}

function ShutShop({ parcel }: { parcel: number }) {
    const [sure, setSure] = useState(false);

    return sure ? (
        <p className="mt-4 text-sm">
            Shut it for good? What it has taken is banked; the fit-out is not refunded.{' '}
            <button
                type="button"
                className="cursor-pointer font-medium text-[#B3261E] underline"
                onClick={() => router.delete(`/city/parcels/${parcel}/shop`, { preserveState: true })}
            >
                Shut the shop
            </button>{' '}
            <button type="button" className="cursor-pointer underline" onClick={() => setSure(false)}>
                Keep trading
            </button>
        </p>
    ) : (
        <button
            type="button"
            className="mt-4 cursor-pointer text-sm text-[#3A2A25]/60 underline hover:text-[#3A2A25]"
            onClick={() => setSure(true)}
        >
            Shut this shop to try something else
        </button>
    );
}

function PriceDial({ price, onChoose }: { price: string; onChoose: (price: string) => void }) {
    return (
        <>
            <div className="mt-2 grid grid-cols-3 gap-2">
                {PRICES.map(([key, name, effect]) => (
                    <Choice key={key} chosen={price === key} onChoose={() => onChoose(key)} title={effect}>
                        <span className="block font-medium">{name}</span>
                    </Choice>
                ))}
            </div>
            <p className="mt-1 text-xs text-[#3A2A25]/60">{PRICES.find(([key]) => key === price)?.[2]}</p>
        </>
    );
}

function Choice(props: { chosen: boolean; onChoose: () => void; title?: string; children: ReactNode }) {
    return (
        <button
            type="button"
            title={props.title}
            aria-pressed={props.chosen}
            onClick={props.onChoose}
            className={`cursor-pointer rounded-xl px-3 py-2 text-left text-sm ${props.chosen ? 'bg-[#3A2A25] text-[#FFF6E9]' : 'bg-[#3A2A25]/8 hover:bg-[#3A2A25]/15'}`}
        >
            {props.children}
        </button>
    );
}

function Desk({ parcel, table, asking, offered, offers_left, offended, limits }: Props) {
    const form = useForm<Terms>({ ...(offered ?? table) });
    const draft = form.data;
    const theirs = effectiveRent(table);
    const mine = effectiveRent(draft);
    const talking = offers_left < 3;
    const agreed = offered !== null && sameTerms(offered, table);
    const path = `/city/parcels/${parcel.id}`;

    return (
        <>
            <section>
                <p className="mb-4 text-sm text-[#3A2A25]/75">
                    <span className="font-serif text-lg text-[#3A2A25] italic">{words(parcel.landlord)}.</span>{' '}
                    {TEMPERS[parcel.landlord]}
                </p>
                <h3 className="font-serif text-xl italic">
                    {agreed ? 'Agreed' : talking ? `${words(parcel.landlord).split(' ')[0]} says` : 'Asking terms'}
                </h3>
                <Summary terms={table} />
            </section>

            <section className="mt-8">
                <div className="flex items-baseline justify-between">
                    <h3 className="font-serif text-xl italic">Your offer</h3>
                    <span className="font-mono text-xs text-[#3A2A25]/60 tabular-nums">
                        {offended
                            ? 'not taking your calls'
                            : `${offers_left} ${offers_left === 1 ? 'offer' : 'offers'} left`}
                    </span>
                </div>

                {/* The lease as a cake: one layer for each thing to agree. */}
                <div className="mt-3 overflow-hidden rounded-t-3xl rounded-b-xl border border-[#3A2A25]/15">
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
                        value={draft.escalation === 'fixed' ? '3% a year' : 'With the city'}
                    >
                        <div className="flex gap-2 text-xs">
                            {(['fixed', 'indexed'] as const).map((choice) => (
                                <button
                                    key={choice}
                                    type="button"
                                    aria-pressed={draft.escalation === choice}
                                    onClick={() => form.setData('escalation', choice)}
                                    className={`cursor-pointer rounded-full px-3 py-1 ${draft.escalation === choice ? 'bg-[#3A2A25] text-[#FFF6E9]' : 'bg-[#3A2A25]/10'}`}
                                >
                                    {choice === 'fixed' ? 'Fixed 3%' : 'City index'}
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
                    <Layer shade="#E6DDF3" label="Renewal" value={draft.renewal ? 'Option to renew' : 'None'}>
                        <label className="flex cursor-pointer items-center gap-2 text-xs">
                            <input
                                type="checkbox"
                                className="size-4 accent-[#E0456B]"
                                checked={draft.renewal}
                                onChange={(event) => form.setData('renewal', event.target.checked)}
                            />
                            The same term again, at the rent it ends on
                        </label>
                    </Layer>
                </div>

                <div className="mt-4 flex items-baseline justify-between">
                    <span className="text-sm text-[#3A2A25]/60">Effective rent</span>
                    <span className="font-mono text-2xl font-medium tabular-nums">
                        {dough(mine)}
                        <span className="text-sm text-[#3A2A25]/60"> / day</span>
                    </span>
                </div>
                <p className="text-right font-mono text-xs tabular-nums" aria-live="polite">
                    {mine < theirs ? (
                        <span className="text-[#2E7D4F]">
                            saves {dough((theirs - mine) * draft.years * DAYS_PER_YEAR)} over the term
                        </span>
                    ) : (
                        <span className="text-[#3A2A25]/60">no better than what is on the table</span>
                    )}
                </p>

                {Object.values(form.errors).map((message) => (
                    <p key={message} className="mt-2 text-sm text-[#B3261E]">
                        {message}
                    </p>
                ))}

                <div className="mt-4 flex gap-2">
                    <button
                        type="button"
                        disabled={form.processing || offended || offers_left === 0}
                        onClick={() => form.post(`${path}/negotiation`, { preserveState: true, preserveScroll: true })}
                        className="grow cursor-pointer rounded-full bg-[#3A2A25] px-5 py-3 font-medium text-[#FFF6E9] hover:bg-[#2a1e1a] disabled:cursor-default disabled:opacity-40"
                    >
                        {offers_left === 0 ? 'That was their last word' : 'Make this offer'}
                    </button>
                    {talking && (
                        <button
                            type="button"
                            onClick={() => router.delete(`${path}/negotiation`, { preserveState: true })}
                            className="cursor-pointer rounded-full border border-[#3A2A25]/25 px-5 py-3 text-sm font-medium hover:bg-[#3A2A25]/5"
                        >
                            Start over
                        </button>
                    )}
                </div>
            </section>
        </>
    );
}

function Summary({ terms }: { terms: Terms }) {
    const extras = [
        terms.free_days > 0 && `${terms.free_days} days free`,
        terms.allowance > 0 && `${dough(terms.allowance)} towards fitting out`,
        terms.renewal && 'an option to renew',
    ].filter(Boolean);

    return (
        <p className="mt-1 text-sm">
            {terms.years} {terms.years === 1 ? 'year' : 'years'} at <strong>{dough(terms.rent)}</strong> a day, rising{' '}
            {terms.escalation === 'fixed' ? '3% a year' : 'with the city’s rents'}
            {extras.length > 0 ? `, with ${extras.join(', ')}` : ''}.
        </p>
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
        <div className="border-b border-[#3A2A25]/10 px-4 py-2.5 last:border-b-0" style={{ background: shade }}>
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
            className="block w-full accent-[#E0456B]"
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
