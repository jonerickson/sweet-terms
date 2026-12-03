import { expect, test } from 'vite-plus/test';

import { scatter, transmittance } from './atmosphere';

test('the noon sky is blue overhead and paler at the horizon', () => {
    const sun: [number, number, number] = [0, 1, 0];
    const overhead = scatter([0.6, 0.8, 0], sun);
    const horizon = scatter([0.999, 0.04, 0], sun);

    expect(overhead[2]).toBeGreaterThan(overhead[0] * 2);
    expect(horizon[0] / horizon[2]).toBeGreaterThan(overhead[0] / overhead[2]);
    expect(horizon[1]).toBeGreaterThan(overhead[1]);
});

test('a low sun reaches the ground dimmer and redder than a high one', () => {
    const high = transmittance([0, 1, 0]);
    const low = transmittance([Math.cos(0.05), Math.sin(0.05), 0]);

    expect(low[0]).toBeLessThan(high[0]);
    expect(low[2] / low[0]).toBeLessThan((high[2] / high[0]) * 0.5);
});
