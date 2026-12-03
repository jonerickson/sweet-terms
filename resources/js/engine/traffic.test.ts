import { expect, test } from 'vite-plus/test';

import { type CityPack, NO_EDGE, UNITS_PER_M } from '../net/worldFiles';
import { FLOATS_PER_GLOW } from './boxes';
import { ROAD_HALF_WIDTHS_M, cityGeometry } from './cityGeometry';
import { busyness, createTraffic } from './traffic';

const BLOCK_M = 90;

/** A square grid of streets with an arterial down the middle, and nothing else. */
function grid(side: number): CityPack {
    const node = (column: number, row: number) => row * side + column;
    const nodes = new Uint32Array(side * side * 2);
    const edges: number[] = [];
    const roads: number[] = [];
    const outEdges = new Uint16Array(side * side * 4).fill(NO_EDGE);
    const join = (a: number, b: number, road: number) => {
        for (const [from, to] of [
            [a, b],
            [b, a],
        ]) {
            outEdges[from * 4 + outEdges.subarray(from * 4, from * 4 + 4).indexOf(NO_EDGE)] = edges.length / 3;
            edges.push(from, to, BLOCK_M * UNITS_PER_M);
        }
        roads.push(road);
    };
    for (let row = 0; row < side; row++) {
        for (let column = 0; column < side; column++) {
            nodes.set([column * BLOCK_M * UNITS_PER_M, row * BLOCK_M * UNITS_PER_M], node(column, row) * 2);
            if (column + 1 < side) {
                join(node(column, row), node(column + 1, row), row === 3 ? 2 : 0);
            }
            if (row + 1 < side) {
                join(node(column, row), node(column, row + 1), 0);
            }
        }
    }
    return {
        columns: side,
        rows: side,
        nodes,
        edges: new Uint16Array(edges),
        outEdges,
        roads: new Uint8Array(roads),
        river: new Int32Array(0),
    };
}

function driven(seconds: number) {
    const city = grid(7);
    const traffic = createTraffic(city, cityGeometry(city));
    for (let step = 0; step < seconds * 10; step++) {
        traffic.drive(0.1, 1, 1);
    }
    return traffic;
}

test('cars keep to the right of their street and inside its kerbs', () => {
    const traffic = driven(120);
    expect(traffic.cars).toBeGreaterThan(20);

    let onTheStreet = 0;
    for (let car = 0; car < traffic.cars; car++) {
        const seen = traffic.inspect(car);
        if (seen.turning) {
            continue;
        }
        onTheStreet++;
        const [x, z] = [seen.x - seen.from[0], seen.z - seen.from[1]];
        const along = x * seen.heading[0] + z * seen.heading[1];
        const right = z * seen.heading[0] - x * seen.heading[1];
        expect(along).toBeGreaterThan(0);
        expect(along).toBeLessThan(seen.span);
        expect(right).toBeGreaterThan(1);
        expect(right).toBeLessThan(ROAD_HALF_WIDTHS_M[seen.rank] - 1.5);
        // Never more than a few degrees off the line of the street, even while changing lane.
        expect(seen.ahead[0] * seen.heading[0] + seen.ahead[1] * seen.heading[1]).toBeGreaterThan(0.99);
    }
    expect(onTheStreet).toBeGreaterThan(traffic.cars / 2);
});

test('traffic flows, and no car is driven into another', () => {
    const traffic = driven(60);
    const before = Array.from({ length: traffic.cars }, (_, car) => traffic.inspect(car));
    for (let step = 0; step < 300; step++) {
        traffic.drive(0.1, 1, 0);
    }

    let moved = 0;
    for (let car = 0; car < traffic.cars; car++) {
        const seen = traffic.inspect(car);
        moved += Math.hypot(seen.x - before[car].x, seen.z - before[car].z) > 20 ? 1 : 0;
        for (let other = 0; other < car; other++) {
            const there = traffic.inspect(other);
            if (!seen.turning && !there.turning && seen.edge === there.edge) {
                expect(Math.hypot(seen.x - there.x, seen.z - there.z)).toBeGreaterThan(3);
            }
        }
    }
    expect(moved).toBeGreaterThan(traffic.cars / 2);
});

test('no car snaps round, jumps, or goes back the way it came', () => {
    const traffic = driven(5);
    let before = Array.from({ length: traffic.cars }, (_, car) => traffic.inspect(car));
    let corners = 0;
    for (let step = 0; step < 1800; step++) {
        traffic.drive(0.1, 1, 0);
        const now = Array.from({ length: traffic.cars }, (_, car) => traffic.inspect(car));
        now.forEach((seen, car) => {
            const was = before[car];
            const swung = seen.ahead[0] * was.ahead[0] + seen.ahead[1] * was.ahead[1];
            // A tenth of a second turns a car fifteen degrees at the very most.
            expect(swung).toBeGreaterThan(0.96);
            expect(Math.hypot(seen.x - was.x, seen.z - was.z)).toBeLessThan(3);
            expect(seen.edge).not.toBe(was.edge ^ 1);
            corners += seen.edge === was.edge ? 0 : 1;
        });
        before = now;
    }
    expect(corners).toBeGreaterThan(traffic.cars);
});

test('lamps are lit after dark, and only as much traffic is out as is asked for', () => {
    const traffic = driven(1);
    expect(traffic.moving.glowCount).toBe(traffic.cars);
    expect(traffic.moving.glows[FLOATS_PER_GLOW - 1]).toBe(1);

    traffic.drive(0.1, 0.5, 0);
    expect(traffic.moving.glowCount).toBe(0);
    expect(traffic.moving.count).toBe(Math.round(traffic.cars / 2) * 3);
});

test('signals stand where the arterial is crossed, and go through green, amber and red', () => {
    const city = grid(7);
    const traffic = createTraffic(city, cityGeometry(city));
    expect(traffic.signals.count).toBeGreaterThan(12);

    const shown = new Set<number>();
    for (let step = 0; step < 400; step++) {
        traffic.drive(0.1, 1, 0);
        shown.add(traffic.signals.boxes[10]);
    }
    expect([...shown].sort((a, b) => a - b)).toEqual([26, 27, 28]);
});

test('traffic queues at a red light and moves off again', () => {
    const traffic = driven(30);
    let [waited, moved] = [0, 0];
    const standing = new Set<number>();
    for (let step = 0; step < 900; step++) {
        traffic.drive(0.1, 1, 0);
        for (let car = 0; car < traffic.cars; car++) {
            const { speed } = traffic.inspect(car);
            if (speed < 0.05 && !standing.has(car)) {
                standing.add(car);
                waited++;
            } else if (speed > 3 && standing.delete(car)) {
                moved++;
            }
        }
    }
    expect(waited).toBeGreaterThan(10);
    expect(moved).toBeGreaterThan(waited / 2);
});

test('the roads are busiest by day and never empty', () => {
    expect(busyness(0.5)).toBe(1);
    expect(busyness(0.125)).toBeCloseTo(0.33);
    expect(busyness(0.92)).toBeLessThan(0.6);
});
