import { expect, test } from 'vite-plus/test';

import { FrameKind, decodeHeader, decodeTick } from './protocol';

// The same bytes are asserted by `the_departure_layout_is_stable` in crates/city-sim/src/protocol.rs.
const GOLDEN_TICK = new Uint8Array([
    2, 0, 2, 0, 9, 0, 0, 0, 13, 0, 0, 0, 1, 9, 0, 0, 5, 0x02, 0x01, 96, 0xac, 0x02, 0x0b, 0x0a, 159,
]);

test('a frame header decodes little-endian fields', () => {
    const header = decodeHeader(new DataView(GOLDEN_TICK.buffer));

    expect(header).toEqual({ kind: FrameKind.Tick, flags: 0, epoch: 2, tick: 9, len: 13 });
});

test('departures decode into agent and packed destination-speed pairs', () => {
    const into = new Uint32Array(8);

    const frame = decodeTick(new DataView(GOLDEN_TICK.buffer), 0, into);

    expect(frame.departs).toBe(2);
    expect([...into.subarray(0, 4)]).toEqual([5, 0x0102 | (96 << 16), 305, 0x0a0b | (159 << 16)]);
});

// The same bytes are asserted by `errands_ride_in_a_section_of_their_own` in crates/city-sim/src/protocol.rs.
test("errands are packed above each departure's speed", () => {
    const withErrands = new Uint8Array([...GOLDEN_TICK, 2, 2, 0, 0, 0, 4]);
    withErrands[8] = 19;
    const into = new Uint32Array(8);

    expect(decodeTick(new DataView(withErrands.buffer), 0, into).departs).toBe(2);
    expect([...into.subarray(0, 4)]).toEqual([5, 0x0102 | (96 << 16), 305, (0x0a0b | (159 << 16) | (4 << 24)) >>> 0]);
});

test('unknown sections are skipped and cut-off frames are rejected', () => {
    const extended = new Uint8Array([...GOLDEN_TICK, 200, 2, 0, 0, 0xaa, 0xbb]);
    extended[8] = 19;

    expect(decodeTick(new DataView(extended.buffer), 0, new Uint32Array(8)).departs).toBe(2);
    expect(() => decodeTick(new DataView(extended.buffer.slice(0, 30)), 0, new Uint32Array(8))).toThrow(RangeError);
});
