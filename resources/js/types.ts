import type { Terms } from './support/terms';

export type Holding = 'free' | 'mine' | 'taken';

/** A parcel as the map shows it. */
export interface Pin {
    id: number;
    number: number;
    rent: number;
    holding: Holding;
    /** What a player trades as here, if anyone does. */
    shop: string | null;
    /** What anyone at all sells here, an independent included. */
    trade: string | null;
    /** The intersection customers arrive at. */
    door: number;
}

export interface Player {
    name: string;
    cash: number;
    days_in_the_red: number;
    urgent: number;
}

/** What every page of the game is sent, whatever else it shows. */
export interface Shared {
    player: Player | null;
    pins?: Pin[];
    parcel?: { number: number };
    [key: string]: unknown;
}

export interface ParcelSummary {
    id: number;
    number: number;
    tier: string;
    kind: string;
    landlord: string;
    market_rent: number;
}

export interface Lease {
    terms: Terms;
    deposit: number;
    starts_at: string;
    ends_at: string;
    renew_by: string | null;
    renewed_at: string | null;
}

export interface Shop {
    concept: string;
    price: string;
    visits: number;
    served: number;
    /** One bit each for morning, midday, evening and night. */
    hours: number;
}

/** One settled day of a lease's books. `date` comes from the server already written out. */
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

export type Band = 'quiet' | 'steady' | 'busy' | 'heaving';

export interface Prospect {
    footfall: (Band | null)[];
    rivals: [string, number][];
    rent_against_typical: number;
    predecessor: { days: number; term: number } | null;
    /** `taken` comes from the server already written out. */
    count: { taken: string; hours: number[] } | null;
    fee: number;
}

/** Everything the page of one parcel is sent. */
export interface ParcelProps {
    parcel: ParcelSummary;
    holding: Holding;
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
