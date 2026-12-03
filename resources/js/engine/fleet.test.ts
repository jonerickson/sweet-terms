import { expect, test } from 'vite-plus/test';

import type { CityGeometry } from './cityGeometry';
import { createFleet } from './fleet';

const HALF_M = 35;
const YACHT = 3;

/** A river that winds from west to east past one bridge, which has three piers. */
function river(): CityGeometry {
    const reaches = 80;
    const course = new Float32Array(reaches * 3);
    for (let reach = 0; reach < reaches; reach++) {
        course.set([reach * 16 - 640, 30 * Math.sin(reach / 9), HALF_M], reach * 3);
    }
    return {
        nodes: new Float32Array([0, -70, 0, 70]),
        edges: new Uint32Array([0 | (1 << 16), 0, 1 | (0 << 16), 0]),
        streets: new Float32Array([0, -70, 0, 70]),
        roads: new Float32Array(4),
        outEdges: new Uint32Array(8),
        river: course,
        half: 700,
    };
}

test('boats stay on the water and pass a bridge between its piers', () => {
    const fleet = createFleet(river());
    expect(fleet.boats).toBeGreaterThan(12);
    expect(fleet.bridges).toEqual([0]);

    let passages = 0;
    for (let seconds = 0; seconds < 1200; seconds += 0.5) {
        fleet.sail(seconds);
        for (let boat = 0; boat < fleet.boats; boat++) {
            const berth = fleet.berth(boat);
            expect(Math.abs(berth.across)).toBeLessThan(0.95);
            if (berth.under) {
                passages++;
                expect(berth.kind).not.toBe(YACHT);
                // Piers stand at the middle and half way to either bank.
                const pier = Math.min(...[-0.5, 0, 0.5].map((stands) => Math.abs(stands - berth.across)));
                expect(pier).toBeGreaterThan(0.15);
            }
        }
    }
    expect(passages).toBeGreaterThan(10);
});

test('a city with no river has no boats', () => {
    const dry = { ...river(), river: new Float32Array(0) };
    const fleet = createFleet(dry);
    fleet.sail(10);
    expect(fleet.boats).toBe(0);
    expect(fleet.moving.count).toBe(0);
});

test('boats keep clear of the pier downstream of the highway bridge', () => {
    const geometry = river();
    geometry.roads[0] = 3;
    const fleet = createFleet(geometry);

    let passes = 0;
    for (let seconds = 0; seconds < 1200; seconds += 0.5) {
        fleet.sail(seconds);
        for (let boat = 0; boat < fleet.boats; boat++) {
            const berth = fleet.berth(boat);
            // The pier is 120 m east of the bridge and its head is 48 m wide.
            if (Math.abs(berth.x - 120) < 24) {
                passes++;
                expect(berth.across).toBeGreaterThan(0.3);
            }
        }
    }
    expect(passes).toBeGreaterThan(10);
});
