/** The trades a shop can ply, in the simulation's order: a citizen's errand is one more than the trade's place here. */
export const TRADES = ['bakery', 'lunch_counter', 'boutique', 'night_spot', 'corner_grocer'] as const;
export type Trade = (typeof TRADES)[number];

/** The colour of each trade's customers and beam; `trade_colour` in `shaders/city/scene.wgsl`. */
export const TRADE_COLOURS: Record<Trade, string> = {
    bakery: '#F2B33D',
    lunch_counter: '#F0643C',
    boutique: '#E05AA8',
    night_spot: '#8E7CFF',
    corner_grocer: '#4CC777',
};

export const errandFor = (trade: string): number => TRADES.indexOf(trade as Trade) + 1;

/** When each trade is busiest: `peak` on the choice of what to sell, `busy` as the guide tells it. */
export const TRADE_HOURS: Record<Trade, { peak: string; busy: string }> = {
    bakery: { peak: 'Mornings', busy: 'Mornings.' },
    lunch_counter: { peak: 'Midday', busy: 'Midday.' },
    boutique: { peak: 'Afternoons', busy: 'Afternoons and evenings.' },
    night_spot: { peak: 'After dark', busy: 'After dark.' },
    corner_grocer: { peak: 'All day, gently', busy: 'Steady all day, never busy.' },
};

/** How a shop may be priced, and what each does to its custom. */
export const PRICES = [
    ['bargain', 'Bargain', 'Everyone comes; each spends little'],
    ['everyday', 'Everyday', 'The middle of the road'],
    ['fancy', 'Fancy', 'Few can afford it; those who can spend well'],
] as const;

export const colourOf = (trade: string): string => TRADE_COLOURS[trade as Trade];
