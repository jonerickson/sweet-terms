/** The binary wire format. Mirrors `crates/city-sim/src/protocol.rs`; both sides assert the same golden bytes. */

export const HEADER_LEN = 12;
const SECTION_HEADER_LEN = 4;

export const FrameKind = { Welcome: 1, Tick: 2, Pong: 3, Resync: 4, GoAway: 5, Telemetry: 6, Density: 7 } as const;
const SECTION_DEPARTS = 1;
const SECTION_ERRANDS = 2;

export interface FrameHeader {
    kind: number;
    flags: number;
    epoch: number;
    tick: number;
    len: number;
}

export interface TickFrame {
    header: FrameHeader;
    /** How many citizens set off this tick. */
    departs: number;
}

export function decodeHeader(view: DataView, offset = 0): FrameHeader {
    if (view.byteLength - offset < HEADER_LEN) {
        throw new RangeError('truncated frame header');
    }
    return {
        kind: view.getUint8(offset),
        flags: view.getUint8(offset + 1),
        epoch: view.getUint16(offset + 2, true),
        tick: view.getUint32(offset + 4, true),
        len: view.getUint32(offset + 8, true),
    };
}

/**
 * Decode a tick frame's departures into `into` as pairs of `[agent, dest | speed << 16 | errand << 24]`, the layout the
 * GPU consumes directly. Unknown sections are skipped.
 */
export function decodeTick(view: DataView, offset: number, into: Uint32Array): TickFrame {
    const header = decodeHeader(view, offset);
    const end = offset + HEADER_LEN + header.len;
    if (end > view.byteLength) {
        throw new RangeError('truncated frame');
    }

    let cursor = offset + HEADER_LEN;
    let departs = 0;
    while (cursor < end) {
        const kind = view.getUint8(cursor);
        const len = view.getUint16(cursor + 1, true) | (view.getUint8(cursor + 3) << 16);
        const sectionEnd = cursor + SECTION_HEADER_LEN + len;
        if (sectionEnd > end) {
            throw new RangeError('truncated section');
        }
        cursor += SECTION_HEADER_LEN;

        if (kind === SECTION_DEPARTS) {
            let agent = 0;
            while (cursor < sectionEnd) {
                let delta = 0;
                let shift = 0;
                let byte: number;
                do {
                    byte = view.getUint8(cursor++);
                    delta += (byte & 0x7f) * 2 ** shift;
                    shift += 7;
                } while (byte & 0x80);

                agent += delta;
                into[departs * 2] = agent;
                into[departs * 2 + 1] = view.getUint16(cursor, true) | (view.getUint8(cursor + 2) << 16);
                cursor += 3;
                departs++;
            }
        } else if (kind === SECTION_ERRANDS) {
            // A byte for each departure in the section before: what the citizen is going out to buy.
            for (let index = 0; index < departs && cursor < sectionEnd; index++) {
                into[index * 2 + 1] |= view.getUint8(cursor++) << 24;
            }
        }
        cursor = sectionEnd;
    }

    return { header, departs };
}
