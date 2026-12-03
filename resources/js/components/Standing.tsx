import { daysSince, daysUntil, useNow } from '../support/dates';
import { dough, rentOn, signed, toneOf } from '../support/terms';
import type { ParcelProps } from '../types';
import { leftADay } from './Books';
import { Figures, Stat } from './Figures';

/** Where things stand, in three figures: the first thing read, and often the only one. */
export default function Standing({
    parcel,
    holding,
    lease,
    books,
    shop,
    prospect,
    table,
    deposit,
    lettable,
}: ParcelProps) {
    const now = useNow();

    if (holding === 'mine' && lease && books) {
        const day = daysSince(lease.starts_at, now);
        const daysLeft = daysUntil(lease.ends_at, now);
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
                    tone={left === null ? undefined : toneOf(left)}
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
