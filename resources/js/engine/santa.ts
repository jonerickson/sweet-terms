import { FLOATS_PER_BOX } from '../net/worldFiles';

/** Palette entries `shaders/city/buildings.wgsl` paints a prop with. */
const CREAM = 0;
const GOLD = 3;
const BROWN = 8;
const RUST = 15;
const LAMP = 20;
const SANTA_RED = 22;
const RED_NOSE = 23;
const PROP = 3;

/** The city is a miniature, and a sleigh to scale would be a speck from where it is watched. */
const SCALE = 2.6;
const CIRCUIT_M = [760, 520];
const ALTITUDE_M = 215;
const SPEED_M_PER_S = 34;
const TEAM = [
    [5, -0.85],
    [5, 0.85],
    [8.2, -0.85],
    [8.2, 0.85],
    [11.4, -0.85],
    [11.4, 0.85],
    [14.6, -0.85],
    [14.6, 0.85],
    [18.2, 0],
];

/** Boxes in one sleigh and team; see `fly`. */
export const SANTA_BOXES = 13 + TEAM.length * 9 + 1;

/** Whether the sleigh is out: all December where the player is, or any day with `?santa`. */
export function santaIsOut(query: URLSearchParams, today = new Date()): boolean {
    return today.getMonth() === 11 || query.has('santa');
}

/** How far round the circuit the sleigh is, in radians. */
function bearing(seconds: number): number {
    const lap = (2 * Math.PI * Math.hypot(CIRCUIT_M[0], CIRCUIT_M[1])) / Math.SQRT2;
    return ((seconds * SPEED_M_PER_S) / lap) * 2 * Math.PI;
}

/** The point on the ground the sleigh is over, in metres from the middle of the city. */
export function whereabouts(seconds: number): [number, number] {
    const turn = bearing(seconds);
    return [Math.cos(turn) * CIRCUIT_M[0], Math.sin(turn) * CIRCUIT_M[1]];
}

/**
 * Where every part of the sleigh and its team is at a moment, as boxes in the skyline's layout.
 * They fly a wide circuit of downtown, rising and falling a little, with every leg at a gallop.
 */
export function fly(seconds: number, out: Float32Array<ArrayBuffer>): Float32Array<ArrayBuffer> {
    const turn = bearing(seconds);
    const at = whereabouts(seconds);
    const heading = [-Math.sin(turn) * CIRCUIT_M[0], Math.cos(turn) * CIRCUIT_M[1]];
    const length = Math.hypot(heading[0], heading[1]);
    const ahead = [heading[0] / length, heading[1] / length];
    const aside = [-ahead[1], ahead[0]];
    const height = ALTITUDE_M + 14 * Math.sin(seconds * 0.23);

    let cursor = 0;
    /** One box: its middle, `forward` and `right` of the sleigh and `up` from its runners, then its size. */
    const box = (
        forward: number,
        right: number,
        up: number,
        long: number,
        wide: number,
        tall: number,
        paint: number,
    ) => {
        out[cursor++] = at[0] + (ahead[0] * forward + aside[0] * right) * SCALE;
        out[cursor++] = at[1] + (ahead[1] * forward + aside[1] * right) * SCALE;
        out[cursor++] = ahead[0];
        out[cursor++] = ahead[1];
        out[cursor++] = (long / 2) * SCALE;
        out[cursor++] = (wide / 2) * SCALE;
        out[cursor++] = tall * SCALE;
        out[cursor++] = height + up * SCALE;
        out[cursor++] = 0.5;
        out[cursor++] = PROP;
        out[cursor++] = paint;
        out[cursor++] = 0;
    };

    // The sleigh: runners, tub, a high back and a dash, with a lantern at each front corner.
    box(0.2, -0.75, 0, 4.4, 0.12, 0.14, GOLD);
    box(0.2, 0.75, 0, 4.4, 0.12, 0.14, GOLD);
    box(0, 0, 0.3, 3.4, 1.6, 0.85, SANTA_RED);
    box(-1.55, 0, 1.15, 0.3, 1.6, 1.0, SANTA_RED);
    box(1.6, 0, 1.15, 0.2, 1.6, 0.35, SANTA_RED);
    box(1.75, -0.7, 1.2, 0.22, 0.22, 0.3, LAMP);
    box(1.75, 0.7, 1.2, 0.22, 0.22, 0.3, LAMP);
    // The sack behind him, then the man himself: coat, head, beard, hat and its bobble.
    box(-0.85, 0, 1.15, 1.1, 1.3, 1.25, BROWN);
    box(0.45, 0, 1.15, 0.85, 0.95, 1.05, SANTA_RED);
    box(0.5, 0, 2.2, 0.5, 0.5, 0.48, CREAM + 6);
    box(0.78, 0, 2.05, 0.16, 0.5, 0.36, CREAM);
    box(0.45, 0, 2.68, 0.52, 0.52, 0.4, SANTA_RED);
    // The traces, from the dash to the leader.
    box(9.8, 0, 1.25, 16.6, 0.05, 0.05, BROWN);

    TEAM.forEach(([forward, right], deer) => {
        const stride = seconds * 7.5 + deer * 1.3;
        const bound = 0.16 * Math.sin(stride);
        box(forward, right, 0.95 + bound, 1.7, 0.6, 0.65, RUST);
        box(forward + 1.05, right, 1.55 + bound, 0.6, 0.38, 0.42, RUST);
        box(forward + 1.0, right - 0.2, 1.97 + bound, 0.08, 0.08, 0.5, CREAM);
        box(forward + 1.0, right + 0.2, 1.97 + bound, 0.08, 0.08, 0.5, CREAM);
        box(forward - 0.85, right, 1.4 + bound, 0.14, 0.2, 0.2, CREAM);
        // Front legs reach forward as the back legs push off.
        for (const [where, phase] of [
            [0.6, 0],
            [-0.6, Math.PI],
        ]) {
            const reach = 0.35 * Math.sin(stride + phase);
            const tucked = 0.2 * Math.max(0, Math.cos(stride + phase));
            box(forward + where + reach, right - 0.18, 0.1 + bound + tucked, 0.14, 0.14, 0.85 - tucked, BROWN);
            box(forward + where + reach, right + 0.18, 0.1 + bound + tucked, 0.14, 0.14, 0.85 - tucked, BROWN);
        }
    });
    // The leader's nose, which is the one light in the team.
    const [lead] = TEAM[TEAM.length - 1];
    box(lead + 1.4, 0, 1.6 + 0.16 * Math.sin(seconds * 7.5 + (TEAM.length - 1) * 1.3), 0.2, 0.2, 0.2, RED_NOSE);

    if (cursor !== SANTA_BOXES * FLOATS_PER_BOX) {
        throw new Error('The sleigh has lost a box.');
    }
    return out;
}
