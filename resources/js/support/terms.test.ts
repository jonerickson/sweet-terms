import { expect, test } from 'vite-plus/test';

import {
    ROUNDS,
    STOCK_PERCENT,
    type Terms,
    effectiveRent,
    owed,
    rentOn,
    share,
    signed,
    spelled,
    toneOf,
    words,
} from './terms';

const plain: Terms = { years: 2, rent: 1000, escalation: 'fixed', free_days: 0, allowance: 0, renewal: false };

test('rent rises once a lease year, to the nearest five', () => {
    expect(rentOn(plain, 6)).toBe(1000);
    expect(rentOn(plain, 7)).toBe(1030);
    expect(rentOn({ ...plain, escalation: 'indexed' }, 14)).toBe(1040);
});

test('giveaways come off the effective rent', () => {
    expect(effectiveRent(plain)).toBe(1015);
    expect(effectiveRent({ ...plain, free_days: 4, allowance: 2000 })).toBe(586);
});

test('money is signed, or marked only when owed', () => {
    expect(signed(1200)).toBe('+Ð1,200');
    expect(signed(-40)).toBe('−Ð40');
    expect(owed(1200)).toBe('Ð1,200');
    expect(owed(-40)).toBe('−Ð40');
    expect([toneOf(-1), toneOf(0)]).toEqual(['bad', 'good']);
});

test('the rules are said in words', () => {
    expect(spelled(ROUNDS)).toBe('three');
    expect(share(STOCK_PERCENT)).toBe('a quarter');
    expect(share(30)).toBe('30%');
    expect(words('nana_dolce')).toBe('Nana Dolce');
    expect(words('main_street')).toBe('Main street');
});
