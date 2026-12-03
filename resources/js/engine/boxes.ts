import { FLOATS_PER_BOX } from '../net/worldFiles';

/** Kinds of box for things that move: the same numbers as in `shaders/city/buildings.wgsl` and `box.wgsl`; change them together. */
export const PROP = 3;
export const BODY = 8;
export const CABIN = 9;
export const HULL = 10;
export const SAIL = 11;

/** Palette entries for props, as `buildings.wgsl` paints them; change the two together. */
export const CREAM = 0;
export const GOLD = 3;
export const BROWN = 8;
export const RUST = 15;
export const STEEL = 16;
export const LAMP = 20;
export const SANTA_RED = 22;
export const RED_NOSE = 23;
export const PORT = 24;
export const STARBOARD = 25;
/** A traffic signal at green; amber and red are the two entries after it. */
export const SIGNAL_GREEN = 26;

export const FLOATS_PER_GLOW = 8;
/** Kinds of patch that `shaders/city/glows.wgsl` lays on the ground, which knows them by the same numbers. */
export const BEAM = 0;
export const WASH = 1;

/** Boxes and patches of light for things that are not part of the skyline, most of them rebuilt every frame. */
export interface Moving {
    /** Boxes in the skyline's layout, of which the first `count` are to be drawn. */
    boxes: Float32Array<ArrayBuffer>;
    count: number;
    /**
     * Kept by an owner whose boxes seldom change: they are sent to the GPU only while this is set, and
     * whoever sends them clears it. Left out, they are sent every frame.
     */
    dirty?: boolean;
    /** Patches in the layout `glows.wgsl` reads. */
    glows: Float32Array<ArrayBuffer>;
    glowCount: number;
}

/** Where something is and which way it points, in metres from the middle of the city. */
export interface Pose {
    x: number;
    z: number;
    /** A unit vector along its length. */
    ahead: [number, number];
    /** The height of its foot. */
    base: number;
}

/**
 * Writes boxes placed relative to a pose: `forward` and `right` of its middle and `up` from its
 * foot, then length, width and height. Returns the index after the last box written.
 */
export function boxWriter(out: Float32Array) {
    let cursor = 0;
    return {
        get count() {
            return cursor / FLOATS_PER_BOX;
        },
        seek(box: number) {
            cursor = box * FLOATS_PER_BOX;
        },
        put(
            pose: Pose,
            forward: number,
            right: number,
            up: number,
            long: number,
            wide: number,
            tall: number,
            kind: number,
            paint: number,
            variant = 0,
            /** -1 turns the box end for end. */
            facing = 1,
        ) {
            const ax = pose.ahead[0];
            const az = pose.ahead[1];
            out[cursor++] = pose.x + ax * forward - az * right;
            out[cursor++] = pose.z + az * forward + ax * right;
            out[cursor++] = ax * facing;
            out[cursor++] = az * facing;
            out[cursor++] = long / 2;
            out[cursor++] = wide / 2;
            out[cursor++] = tall;
            out[cursor++] = pose.base + up;
            out[cursor++] = 0.5;
            out[cursor++] = kind;
            out[cursor++] = paint;
            out[cursor++] = variant;
        },
    };
}

/** Repeatable dice for scenery that every browser makes up for itself. */
export function mulberry(seed: number): () => number {
    let state = seed >>> 0;
    return () => {
        state = (state + 0x6d2b79f5) >>> 0;
        let mixed = Math.imul(state ^ (state >>> 15), state | 1);
        mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
        return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
    };
}
