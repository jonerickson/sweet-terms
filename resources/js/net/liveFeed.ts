import { FrameKind, decodeHeader } from './protocol';
import { type Keyframe, decodeKeyframe } from './worldFiles';

export interface LiveFeedHandlers {
    /** A complete picture of the city. Every later tick frame follows on from it. */
    onKeyframe(keyframe: Keyframe): void;
    /** One tick frame, in order, with nothing missing since the last keyframe. */
    onTick(frame: ArrayBuffer): void;
    onStatus(status: string): void;
}

export interface LiveFeed {
    /** Stop listening for now, as when what has arrived is too old to be worth playing. */
    pause(): void;
    /** Start again from a fresh keyframe after `pause`. */
    resume(): void;
    leave(): void;
}

/**
 * Tick frames waiting to be played, at most `limit` of them: a tab left in the background is sent
 * ten a second and plays none, and would otherwise spend as long catching up as it was away.
 */
export function tickQueue(limit: number) {
    let frames: ArrayBuffer[] = [];
    return {
        get length() {
            return frames.length;
        },
        /**
         * Add the next frame. When that is one too many, everything waiting is thrown away and this
         * says so with `false`: frames only make sense in order, so the city must start again from a keyframe.
         */
        push(frame: ArrayBuffer): boolean {
            if (frames.length >= limit) {
                frames = [];
                return false;
            }
            frames.push(frame);
            return true;
        },
        shift: () => frames.shift(),
        clear() {
            frames = [];
        },
    };
}

const RETRY_MS = 1500;
/** After being told to start over, the next keyframe is at most a couple of seconds away. */
const RESYNC_MS = 400;

/**
 * Follow the live city: fetch a keyframe, then stream the ticks after it. A dropped socket, a
 * restarted simulation, or falling too far behind all recover the same way, from a fresh keyframe.
 */
export function joinWorld(handlers: LiveFeedHandlers): LiveFeed {
    let socket: WebSocket | undefined;
    let retry: ReturnType<typeof setTimeout> | undefined;
    let closed = false;
    let paused = false;
    // Counts the times this has started over, so that a join overtaken by a pause gives up.
    let attempt = 0;

    const rejoinSoon = (status: string, delay = RETRY_MS) => {
        if (closed) {
            return;
        }
        handlers.onStatus(status);
        clearTimeout(retry);
        retry = setTimeout(() => void join(), delay * (0.75 + Math.random() / 2));
    };

    const join = async () => {
        const mine = ++attempt;
        let keyframe: Keyframe;
        try {
            const response = await fetch('/api/world/keyframe', { cache: 'no-store' });
            if (mine !== attempt) {
                return;
            }
            if (!response.ok) {
                return rejoinSoon('waiting for the city to open…');
            }
            keyframe = decodeKeyframe(await response.arrayBuffer());
        } catch {
            return mine === attempt ? rejoinSoon('waiting for the server…') : undefined;
        }
        if (closed || mine !== attempt) {
            return;
        }
        handlers.onKeyframe(keyframe);

        const scheme = window.location.protocol === 'https:' ? 'wss' : 'ws';
        const url = `${scheme}://${window.location.host}/api/world/socket?epoch=${keyframe.epoch}&after=${keyframe.tick}`;
        const current = new WebSocket(url);
        current.binaryType = 'arraybuffer';
        socket = current;

        current.onopen = () => handlers.onStatus('live');
        let expected = keyframe.tick + 1;
        let leaving = false;
        let resyncing = false;
        current.onmessage = (event: MessageEvent<ArrayBuffer>) => {
            if (socket !== current) {
                return;
            }
            const header = decodeHeader(new DataView(event.data), 0);
            if (header.kind !== FrameKind.Tick) {
                if (header.kind === FrameKind.Resync) {
                    resyncing = true;
                    current.close();
                } else if (header.kind === FrameKind.GoAway) {
                    // The server closes the socket itself; another one is usually ready straight away.
                    leaving = true;
                }
                return;
            }
            // Playing a frame from another run, or skipping one, would silently corrupt the city.
            if (header.epoch !== keyframe.epoch || header.tick !== expected) {
                resyncing = true;
                current.close();
                return;
            }
            expected++;
            handlers.onTick(event.data);
        };
        current.onclose = () => {
            if (socket === current) {
                rejoinSoon(
                    leaving ? 'the server is restarting…' : 'reconnecting…',
                    resyncing || leaving ? RESYNC_MS : RETRY_MS,
                );
            }
        };
    };

    const hangUp = () => {
        attempt++;
        clearTimeout(retry);
        // Forgotten before it is closed, so that nothing more is heard from it and its closing starts nothing.
        const current = socket;
        socket = undefined;
        current?.close();
    };

    void join();

    return {
        pause() {
            if (!closed && !paused) {
                paused = true;
                hangUp();
                handlers.onStatus('catching up…');
            }
        },
        resume() {
            if (!closed && paused) {
                paused = false;
                void join();
            }
        },
        leave() {
            closed = true;
            hangUp();
        },
    };
}
