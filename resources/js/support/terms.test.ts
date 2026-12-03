import { expect, test } from 'vite-plus/test';

import { type Terms, effectiveRent, rentOn } from './terms';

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
