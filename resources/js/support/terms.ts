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

const WORDS: Record<string, string> = {
    nana_dolce: 'Nana Dolce',
    barb_granite: 'Barb Granite',
    skip_fairweather: 'Skip Fairweather',
};

/** `main_street` as “Main street”, and the landlords by their names. */
export function words(key: string): string {
    return WORDS[key] ?? key.charAt(0).toUpperCase() + key.slice(1).replaceAll('_', ' ');
}
