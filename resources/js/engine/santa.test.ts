import { expect, test } from 'vite-plus/test';

import { FLOATS_PER_BOX } from '../net/worldFiles';
import { SANTA_BOXES, fly, santaIsOut } from './santa';

test('the sleigh is out all December and no other month', () => {
    const nobody = new URLSearchParams();
    expect(santaIsOut(nobody, new Date(2026, 11, 2))).toBe(true);
    expect(santaIsOut(nobody, new Date(2027, 0, 1))).toBe(false);
    expect(santaIsOut(new URLSearchParams('santa'), new Date(2027, 6, 1))).toBe(true);
});

test('the whole team stays together above the rooftops and moves', () => {
    const now = fly(100, new Float32Array(SANTA_BOXES * FLOATS_PER_BOX));
    const later = fly(101, new Float32Array(SANTA_BOXES * FLOATS_PER_BOX));

    for (let box = 0; box < SANTA_BOXES; box++) {
        const [x, z, , , , , tall, base] = now.subarray(box * FLOATS_PER_BOX);
        expect(Math.hypot(x - now[0], z - now[1])).toBeLessThan(70);
        expect(base).toBeGreaterThan(180);
        expect(tall).toBeGreaterThan(0);
    }
    const moved = Math.hypot(later[0] - now[0], later[1] - now[1]);
    expect(moved).toBeGreaterThan(20);
    expect(moved).toBeLessThan(50);
});
