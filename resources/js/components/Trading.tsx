import { useForm } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';

import { useCity } from '../engine/stage';
import { useAct } from '../support/act';
import { partsOpen } from '../support/day';
import { dough, words } from '../support/terms';
import { PRICES, TRADES, TRADE_COLOURS, TRADE_HOURS } from '../support/trades';
import type { ParcelProps, Shop } from '../types';
import { Findings, OrdinaryDay } from './Books';
import Errors from './Errors';
import { Row } from './Figures';

/** Running the shop: what stands out, the till since it was last emptied, and the two dials. */
export function Trading(props: ParcelProps & { shop: Shop; colour: string }) {
    const { parcel, shop, takings_so_far, stock_percent, wage, books, colour } = props;
    const gross = takings_so_far ?? 0;
    const open = partsOpen(shop.hours);
    const stock = Math.floor((gross * stock_percent) / 100);
    // One change at a time: the next is built from what the last one left, not from what it replaced.
    const tuning = useAct();
    const retune = (price: string, hours: number) =>
        tuning.act(
            'put',
            `/city/parcels/${parcel.id}/shop`,
            { price, hours },
            { preserveState: true, preserveScroll: true },
        );

    return (
        <section>
            {books && <Findings findings={books.findings} />}

            <h3 className={`${books && books.findings.length > 0 ? 'mt-6' : ''} text-sm font-medium`}>
                In the till since it was last banked
            </h3>
            <div className="mt-2 flex items-end justify-between gap-4">
                <p className="font-mono text-3xl leading-none tabular-nums">{dough(gross)}</p>
                <p className="text-right text-xs leading-snug text-ink/60">
                    from {shop.visits.toLocaleString()} customers
                    <br />
                    {shop.served.toLocaleString()} served since opening
                </p>
            </div>
            <dl className="mt-3 grid grid-cols-[1fr_auto] gap-y-1 border-t border-ink/10 pt-3 text-sm">
                <Row label={`Stock, ${stock_percent}% of takings`}>−{dough(stock)}</Row>
                <Row label={`Wages for ${open} ${open === 1 ? 'part' : 'parts'} of the day`}>−{dough(wage * open)}</Row>
            </dl>

            <h3 className="mt-7 text-sm font-medium">An ordinary day at your door</h3>
            <div className="mt-2" aria-busy={tuning.processing}>
                {books && (
                    <OrdinaryDay
                        books={books}
                        colour={colour}
                        hours={shop.hours}
                        busy={tuning.processing}
                        onStaff={(hours) => retune(shop.price, hours)}
                    />
                )}
            </div>

            <h3 className="mt-7 text-sm font-medium">Price</h3>
            <PriceDial
                price={shop.price}
                disabled={tuning.processing}
                onChoose={(price) => retune(price, shop.hours)}
            />
            <Errors errors={tuning.errors} />
            {books?.break_even != null && (
                <p className="mt-2 text-xs text-ink/60">
                    At this price and these hours it takes {books.break_even.toLocaleString()} customers a day to cover
                    rent and wages
                    {books.days_counted > 0 && `; you are getting ${books.customers_a_day.toLocaleString()}`}.
                </p>
            )}

            <p className="mt-6 border-t border-ink/10 pt-3 text-xs text-ink/60">
                The till is banked with the rent once a day, and the day’s wages go out with it. Changing price or hours
                is free and the city notices within seconds.
            </p>
            <ShutShop parcel={parcel.id} />
        </section>
    );
}

/** An empty parcel of one's own: choosing what to sell from it. */
export function FitOut({ parcel, fit_out, books }: ParcelProps) {
    const form = useForm({ concept: 'bakery', price: 'everyday' });

    return (
        <section>
            {books && <Findings findings={books.findings} />}
            <h3 className="mt-5 font-serif text-xl italic">Open a shop</h3>
            <p className="mt-1 text-sm text-ink/75">
                Pick what to sell by who walks past and when, and by what your neighbours already sell.
            </p>
            <div className="mt-3 grid grid-cols-2 gap-2">
                {TRADES.map((trade) => (
                    <Choice
                        key={trade}
                        chosen={form.data.concept === trade}
                        onChoose={() => form.setData('concept', trade)}
                    >
                        <span className="flex items-center gap-1.5 font-medium">
                            <span className="size-2 rounded-full" style={{ background: TRADE_COLOURS[trade] }} />
                            {words(trade)}
                        </span>
                        <span className="block text-xs opacity-70">{TRADE_HOURS[trade].peak}</span>
                    </Choice>
                ))}
            </div>
            <PriceDial price={form.data.price} onChoose={(price) => form.setData('price', price)} />
            <Errors errors={form.errors} />
            <button
                type="button"
                disabled={form.processing}
                onClick={() => form.post(`/city/parcels/${parcel.id}/shop`, { preserveState: true })}
                className="mt-5 w-full cursor-pointer rounded-full bg-rose px-5 py-3 font-medium text-paper hover:bg-rose-deep disabled:opacity-50"
            >
                Fit out and open for {dough(fit_out)}
            </button>
        </section>
    );
}

/** The city's custom at this door just now: the same thing the lights in the street are showing. */
export function Pulse({ parcel, colour }: { parcel: number; colour: string }) {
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
                <span className="text-ink/60">Waiting for the city…</span>
            ) : (
                <>
                    <span className="font-mono text-base tabular-nums">{Math.round(now).toLocaleString()}</span>
                    <span className="text-ink/70">
                        {Math.round(now) === 1 ? 'customer' : 'customers'} a minute, right now
                    </span>
                </>
            )}
        </p>
    );
}

/** How many customers a minute the city is sending a parcel's shop just now, once the city is running. */
function useCustom(parcel: number): number | undefined {
    const city = useCity();
    const [rate, setRate] = useState<number>();
    useEffect(() => {
        const read = () => setRate(city?.customersAMinute(parcel));
        read();
        const timer = setInterval(read, 1000);
        return () => clearInterval(timer);
    }, [city, parcel]);
    return rate;
}

function ShutShop({ parcel }: { parcel: number }) {
    const [sure, setSure] = useState(false);
    const shutting = useAct();

    return sure ? (
        <>
            <p className="mt-4 text-sm">
                Shut it for good? What it has taken is banked; the fit-out is not refunded.{' '}
                <button
                    type="button"
                    disabled={shutting.processing}
                    className="cursor-pointer font-medium text-alarm underline disabled:cursor-default disabled:opacity-50"
                    onClick={() =>
                        shutting.act('delete', `/city/parcels/${parcel}/shop`, undefined, { preserveState: true })
                    }
                >
                    Shut the shop
                </button>{' '}
                <button
                    type="button"
                    disabled={shutting.processing}
                    className="cursor-pointer underline disabled:cursor-default disabled:opacity-50"
                    onClick={() => setSure(false)}
                >
                    Keep trading
                </button>
            </p>
            <Errors errors={shutting.errors} />
        </>
    ) : (
        <button
            type="button"
            className="mt-4 cursor-pointer text-sm text-ink/60 underline hover:text-ink"
            onClick={() => setSure(true)}
        >
            Shut this shop to try something else
        </button>
    );
}

function PriceDial(props: { price: string; disabled?: boolean; onChoose: (price: string) => void }) {
    const { price, disabled, onChoose } = props;

    return (
        <>
            <div className="mt-2 grid grid-cols-3 gap-2">
                {PRICES.map(([key, name, effect]) => (
                    <Choice
                        key={key}
                        chosen={price === key}
                        disabled={disabled}
                        onChoose={() => onChoose(key)}
                        title={effect}
                    >
                        <span className="block font-medium">{name}</span>
                    </Choice>
                ))}
            </div>
            <p className="mt-1 text-xs text-ink/60">{PRICES.find(([key]) => key === price)?.[2]}</p>
        </>
    );
}

function Choice(props: {
    chosen: boolean;
    /** Still there to be read and returned to, but a press does nothing just now. */
    disabled?: boolean;
    onChoose: () => void;
    title?: string;
    children: ReactNode;
}) {
    return (
        <button
            type="button"
            title={props.title}
            aria-pressed={props.chosen}
            aria-disabled={props.disabled || undefined}
            onClick={props.onChoose}
            className={`cursor-pointer rounded-xl px-3 py-2 text-left text-sm aria-disabled:cursor-wait ${props.chosen ? 'bg-ink text-paper' : 'bg-ink/8 hover:bg-ink/15'}`}
        >
            {props.children}
        </button>
    );
}
