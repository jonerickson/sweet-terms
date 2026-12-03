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
