import { expect, test } from 'vite-plus/test';

import { createBirds } from './birds';
import type { CityGeometry } from './cityGeometry';

function river(): CityGeometry {
    const course = new Float32Array(80 * 3);
    for (let reach = 0; reach < 80; reach++) {
        course.set([reach * 16 - 640, 30 * Math.sin(reach / 9), 35], reach * 3);
    }
    const none = new Float32Array(0);
    return {
        nodes: none,
        edges: new Uint32Array(0),
        streets: none,
        roads: none,
        outEdges: new Uint32Array(0),
        river: course,
        half: 700,
    };
}

test('the flock stays together over the river, above the bridges and below the towers', () => {
    const birds = createBirds(river());
    for (let step = 0; step < 3000; step++) {
        birds.fly(0.05, step * 0.05);
    }

    expect(birds.moving.count).toBe(birds.birds * 2);
    for (let bird = 0; bird < birds.birds; bird++) {
        const [x, y, z] = birds.whereabouts(bird);
        expect(Math.abs(x)).toBeLessThan(700);
        expect(Math.abs(z)).toBeLessThan(300);
        expect(y).toBeGreaterThan(8);
        expect(y).toBeLessThan(70);
    }
});

test('no two birds fly through one another', () => {
    const birds = createBirds(river());
    for (let step = 0; step < 2000; step++) {
        birds.fly(0.05, step * 0.05);
    }
    for (let bird = 0; bird < birds.birds; bird++) {
        for (let other = 0; other < bird; other++) {
            const [a, b] = [birds.whereabouts(bird), birds.whereabouts(other)];
            expect(Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2])).toBeGreaterThan(1);
        }
    }
});
