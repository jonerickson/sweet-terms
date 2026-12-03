import { expect, test } from 'vite-plus/test';

import { DAYPARTS, clockTime, heldDay, partsOpen, spanOf } from './day';

test('the parts of the day cover all of it, said shortly', () => {
    expect(DAYPARTS.reduce((hours, part) => hours + part.run, 0)).toBe(24);
    expect(DAYPARTS.map(spanOf)).toEqual(['6–11am', '11am–3pm', '3–9pm', '9pm–6am']);
    expect(partsOpen(0b0101)).toBe(2);
});

test('the city clock wraps round midnight', () => {
    expect(clockTime(0)).toBe('12:00 am');
    expect(clockTime(0.5)).toBe('12:00 pm');
    expect(clockTime(1.75)).toBe('6:00 pm');
    expect(clockTime(-0.25)).toBe('6:00 pm');
});

test('a day that is not a number holds nothing', () => {
    const asked = (query: string) => heldDay(new URLSearchParams(query));
    expect(asked('day=0.7')).toBe(0.7);
    expect(asked('day=abc')).toBeUndefined();
    expect(asked('day=')).toBeUndefined();
    expect(asked('quality=low')).toBeUndefined();
});
