import { FrameKind, decodeHeader } from './protocol';
import { type Keyframe, decodeKeyframe } from './worldFiles';

export interface LiveFeedHandlers {
    /** A complete picture of the city. Every later tick frame follows on from it. */
    onKeyframe(keyframe: Keyframe): void;
    /** One tick frame, in order, with nothing missing since the last keyframe. */
    onTick(frame: ArrayBuffer): void;
    onStatus(status: string): void;
}

const RETRY_MS = 1500;
/** After being told to start over, the next keyframe is at most a couple of seconds away. */
const RESYNC_MS = 400;

/**
 * Follow the live city: fetch a keyframe, then stream the ticks after it. A dropped socket, a
 * restarted simulation, or falling too far behind all recover the same way, from a fresh keyframe.
 */
export function joinWorld(handlers: LiveFeedHandlers): () => void {
    let socket: WebSocket | undefined;
    let retry: ReturnType<typeof setTimeout> | undefined;
    let closed = false;

    const rejoinSoon = (status: string, delay = RETRY_MS) => {
        if (closed) {
            return;
        }
        handlers.onStatus(status);
        clearTimeout(retry);
        retry = setTimeout(() => void join(), delay * (0.75 + Math.random() / 2));
    };

    const join = async () => {
        let keyframe: Keyframe;
        try {
            const response = await fetch('/api/world/keyframe', { cache: 'no-store' });
            if (!response.ok) {
                return rejoinSoon('waiting for the city to open…');
            }
            keyframe = decodeKeyframe(await response.arrayBuffer());
        } catch {
            return rejoinSoon('waiting for the server…');
        }
        if (closed) {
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

    void join();

    return () => {
        closed = true;
        clearTimeout(retry);
        socket?.close();
    };
}
