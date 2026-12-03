import { expect, test } from 'vite-plus/test';

import { FLOATS_PER_BOX, decodeSkyline } from './worldFiles';

function pack(version: number): ArrayBuffer {
    const placed = 4;
    const buffer = new ArrayBuffer(24 + placed * FLOATS_PER_BOX * 4 + 2 * 8);
    const view = new DataView(buffer);
    new Uint8Array(buffer).set(new TextEncoder().encode('LOTS'));
    view.setUint16(4, version, true);
    view.setUint32(8, 1, true);
    view.setUint32(12, 2, true);
    view.setUint32(16, placed, true);
    view.setUint32(20, 2, true);
    view.setFloat32(24, 7.25, true);
    view.setFloat32(24 + FLOATS_PER_BOX * 4, 12.5, true);
    // The last box is a tree's crown.
    view.setFloat32(24 + (3 * FLOATS_PER_BOX + 9) * 4, 1, true);

    const parcels = 24 + placed * FLOATS_PER_BOX * 4;
    view.setUint8(parcels + 7, 6);
    view.setUint32(parcels + 8, 2, true);
    view.setUint16(parcels + 12, 4095, true);
    view.setUint8(parcels + 14, 2);
    return buffer;
}

test('a skyline pack decodes into flats, boxes and parcels', () => {
    const skyline = decodeSkyline(pack(2));

    expect(skyline.flats).toHaveLength(FLOATS_PER_BOX);
    expect(skyline.flats[0]).toBe(7.25);
    expect(skyline.structures).toBe(2);
    expect(skyline.total).toBe(3);
    expect(skyline.boxes).toHaveLength(3 * FLOATS_PER_BOX);
    expect(skyline.boxes[0]).toBe(12.5);
    expect(skyline.crowns).toBe(1);
    expect(skyline.parcels).toEqual([
        { building: 0, door: 0, tier: 0, kind: 6 },
        { building: 2, door: 4095, tier: 2, kind: 0 },
    ]);
});

test('a skyline pack from another version of the city is refused', () => {
    expect(() => decodeSkyline(pack(1))).toThrow();
});

test('a file that is not a skyline pack is refused', () => {
    expect(() => decodeSkyline(new ArrayBuffer(32))).toThrow();
});
