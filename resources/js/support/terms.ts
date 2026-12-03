import { nameOf } from './landlords';

/** What a lease says. The server's copy of these sums is `src/support/negotiation.rs`; keep the two alike. */
export interface Terms {
    years: number;
    /** Dough per day in the first year. */
    rent: number;
    escalation: 'fixed' | 'indexed';
    free_days: number;
    allowance: number;
    renewal: boolean;
}

export const DAYS_PER_YEAR = 7;
const YEARLY_RISE = { fixed: 0.03, indexed: 0.02 };
/** What a fixed lease rises by each lease year, for saying so. */
export const FIXED_RISE_PERCENT = Math.round(YEARLY_RISE.fixed * 100);

/**
 * The rules of the house, for the pages that state them. Each repeats a constant on the server, and a
 * page that is sent the figure as a prop should read the prop instead.
 */
/** `ROUNDS` in `src/support/negotiation.rs`: the offers a landlord will hear. */
export const ROUNDS = 3;
/** `MAX_YEARS` in `src/support/negotiation.rs`. */
export const MAX_YEARS = 5;
/** `LEASE_CAP` in `src/actions/leasing.rs`. */
export const LEASE_CAP = 5;
/** `DEPOSIT_DAYS` in `src/actions/leasing.rs`. */
export const DEPOSIT_DAYS = 2;
/** `SECOND_BATCH` in `src/actions/books.rs`: the Dough a bankrupt player starts again with. */
export const SECOND_BATCH = 6000;
/** `STOCK_PERCENT` in `src/actions/shops.rs`. */
export const STOCK_PERCENT = 25;

export function rentOn(terms: Terms, day: number): number {
    const risen = terms.rent * (1 + YEARLY_RISE[terms.escalation]) ** Math.floor(day / DAYS_PER_YEAR);
    return Math.round(risen / 5) * 5;
}

/** Everything paid over the term, less what the landlord gives away, per day. */
export function effectiveRent(terms: Terms): number {
    const days = terms.years * DAYS_PER_YEAR;
    let paid = 0;
    for (let day = 0; day < days; day++) {
        paid += rentOn(terms, day);
    }
    return Math.round((paid - terms.free_days * terms.rent - terms.allowance) / days);
}

export const dough = (amount: number): string => `Ð${Math.round(amount).toLocaleString('en-US')}`;

/** Money that came in or went out: always with its sign. */
export const signed = (amount: number): string => `${amount < 0 ? '−' : '+'}${dough(Math.abs(amount))}`;

/** A balance or a line of the books: marked only when it is below zero. */
export const owed = (amount: number): string => (amount < 0 ? `−${dough(-amount)}` : dough(amount));

export type Tone = 'good' | 'bad';

export const toneOf = (amount: number): Tone => (amount < 0 ? 'bad' : 'good');

/** `main_street` as “Main street”, and the landlords by their names. */
export function words(key: string): string {
    return nameOf(key) ?? key.charAt(0).toUpperCase() + key.slice(1).replaceAll('_', ' ');
}

const NUMBERS = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten'];

/** A small count spelled out, as the game's copy has it. */
export const spelled = (count: number): string => NUMBERS[count] ?? String(count);

const SHARES: Record<number, string> = { 20: 'a fifth', 25: 'a quarter', 50: 'half', 75: 'three quarters' };

/** A percentage as a share, where there is a plain word for it. */
export const share = (percent: number): string => SHARES[percent] ?? `${percent}%`;

export const capitalised = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);
