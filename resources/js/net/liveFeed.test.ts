import { afterEach, expect, test, vi } from 'vite-plus/test';

import { joinWorld, tickQueue } from './liveFeed';
import { FrameKind, HEADER_LEN } from './protocol';

test('a queue keeps frames in order up to its limit', () => {
    const queue = tickQueue(3);
    const frames = [new ArrayBuffer(1), new ArrayBuffer(2), new ArrayBuffer(3)];

    expect(frames.map((frame) => queue.push(frame))).toEqual([true, true, true]);
    expect(queue.length).toBe(3);
    expect(queue.shift()).toBe(frames[0]);
    expect(queue.push(new ArrayBuffer(4))).toBe(true);
    expect(queue.shift()).toBe(frames[1]);
});

test('one frame too many empties the queue, which then fills again', () => {
    const queue = tickQueue(2);
    queue.push(new ArrayBuffer(1));
    queue.push(new ArrayBuffer(1));

    expect(queue.push(new ArrayBuffer(1))).toBe(false);
    expect(queue.length).toBe(0);
    expect(queue.shift()).toBeUndefined();
    expect(queue.push(new ArrayBuffer(1))).toBe(true);
    expect(queue.length).toBe(1);
});

const EPOCH = 3;

/** A keyframe of a city with nobody in it. */
function keyframe(tick: number): ArrayBuffer {
    const buffer = new ArrayBuffer(20);
    new Uint8Array(buffer).set(new TextEncoder().encode('KEYF'));
    const view = new DataView(buffer);
    view.setUint16(6, EPOCH, true);
    view.setUint32(8, tick, true);
    return buffer;
}

function tickFrame(tick: number): ArrayBuffer {
    const buffer = new ArrayBuffer(HEADER_LEN);
    const view = new DataView(buffer);
    view.setUint8(0, FrameKind.Tick);
    view.setUint16(2, EPOCH, true);
    view.setUint32(4, tick, true);
    return buffer;
}

class FakeSocket {
    static opened: FakeSocket[] = [];
    binaryType = '';
    closed = false;
    onopen?: () => void;
    onmessage?: (event: { data: ArrayBuffer }) => void;
    onclose?: () => void;

    constructor(readonly url: string) {
        FakeSocket.opened.push(this);
    }

    close() {
        this.closed = true;
        this.onclose?.();
    }
}

afterEach(() => {
    vi.unstubAllGlobals();
    FakeSocket.opened = [];
});

test('a paused feed hears nothing more, and starts again from a fresh keyframe', async () => {
    let fetched = 0;
    vi.stubGlobal('fetch', () => Promise.resolve(new Response(keyframe(5 + 100 * fetched++))));
    vi.stubGlobal('WebSocket', FakeSocket);
    vi.stubGlobal('window', { location: { protocol: 'http:', host: 'city.test' } });
    const keyframes: number[] = [];
    const ticks: ArrayBuffer[] = [];
    const statuses: string[] = [];

    const feed = joinWorld({
        onKeyframe: (each) => keyframes.push(each.tick),
        onTick: (frame) => ticks.push(frame),
        onStatus: (status) => statuses.push(status),
    });
    await vi.waitFor(() => expect(FakeSocket.opened).toHaveLength(1));
    const [first] = FakeSocket.opened;
    expect(first.url).toBe(`ws://city.test/api/world/socket?epoch=${EPOCH}&after=5`);
    first.onmessage?.({ data: tickFrame(6) });
    expect(ticks).toHaveLength(1);

    feed.pause();
    expect(first.closed).toBe(true);
    expect(statuses.at(-1)).toBe('catching up…');
    first.onmessage?.({ data: tickFrame(7) });
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(ticks).toHaveLength(1);
    expect(fetched).toBe(1);

    feed.resume();
    await vi.waitFor(() => expect(FakeSocket.opened).toHaveLength(2));
    expect(keyframes).toEqual([5, 105]);
    FakeSocket.opened[1].onmessage?.({ data: tickFrame(106) });
    expect(ticks).toHaveLength(2);

    feed.leave();
    expect(FakeSocket.opened[1].closed).toBe(true);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(fetched).toBe(2);
});
