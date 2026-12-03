/**
 * The landlords, and everything the game says of them. How each really bargains is `temper` in
 * `src/support/negotiation.rs`; this is only the telling of it.
 */
export const LANDLORDS = {
    nana_dolce: {
        name: 'Nana Dolce',
        /** On the landlord's own parcels. */
        temper: 'Wants a tenant who stays. Generous with a fit-out, and softens quickly.',
        /** In the guide, as advice. */
        advice: 'Loves a long lease and gives ground fast. Ask her for a fit-out.',
    },
    barb_granite: {
        name: 'Barb Granite',
        temper: 'Never below market, hates giving anything away, and takes a low offer personally.',
        advice: 'Never below market and hates giveaways. Offer under three quarters of the going rent and she hangs up for a day.',
    },
    skip_fairweather: {
        name: 'Skip Fairweather',
        temper: 'Will take less to keep his options open: short terms, no renewals. Moody.',
        advice: 'Goes lowest of all, on short terms with no renewal. Moody.',
    },
} as const;

export type Landlord = keyof typeof LANDLORDS;

export const LANDLORD_KEYS = Object.keys(LANDLORDS) as Landlord[];

const known = (key: string): key is Landlord => key in LANDLORDS;

export const nameOf = (key: string): string | undefined => (known(key) ? LANDLORDS[key].name : undefined);

export const temperOf = (key: string): string | undefined => (known(key) ? LANDLORDS[key].temper : undefined);

/** “Nana Dolce, Barb Granite and Skip Fairweather”. */
export const landlordsByName = (): string => {
    const names = LANDLORD_KEYS.map((key) => LANDLORDS[key].name);
    return `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;
};
