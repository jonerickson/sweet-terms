import type { Quality } from './cityScene';
import type { LiveCity, LiveCityStats } from './liveCity';
import { santaIsOut } from './santa';

export interface Stage {
    city: LiveCity | null;
    stats: LiveCityStats | null;
    failure: string | null;
}

/**
 * The one running city, kept outside React so that it outlives every page drawn over it.
 * Read it with `useSyncExternalStore(subscribe, stage)`.
 */
let current: Stage = { city: null, stats: null, failure: null };
const listeners = new Set<() => void>();

const set = (change: Partial<Stage>) => {
    current = { ...current, ...change };
    listeners.forEach((listener) => listener());
};

export const stage = (): Stage => current;
export const backstage = (): Stage => EMPTY;
const EMPTY: Stage = { city: null, stats: null, failure: null };

export function subscribe(listener: () => void): () => void {
    listeners.add(listener);
    return () => listeners.delete(listener);
}

/** Start the city on a canvas. The returned function stops it and gives the GPU back. */
export function raiseCurtain(canvas: HTMLCanvasElement, query: URLSearchParams, qualities: readonly Quality[]) {
    let cancelled = false;
    const leaving = new AbortController();
    const day = query.get('day');

    import('./liveCity')
        .then(({ runLiveCity }) =>
            runLiveCity(canvas, (stats) => set({ stats }), {
                day: day === null ? undefined : Number(day),
                quality: qualities.find((tier) => tier === query.get('quality')),
                look: lookAt(query.get('look')),
                timers: query.has('timers'),
                santa: santaIsOut(query),
                leaving: leaving.signal,
            }),
        )
        .then((city) => (cancelled ? city.stop() : set({ city })))
        .catch((error: unknown) => {
            if (!leaving.signal.aborted) {
                set({ failure: error instanceof Error ? error.message : String(error) });
            }
        });

    return () => {
        if (cancelled) {
            return;
        }
        cancelled = true;
        leaving.abort();
        current.city?.stop();
        set(EMPTY);
    };
}

/**
 * `?look=x,z,distance,tilt,turn` opens on one place, in metres from the middle of the city; tilt is
 * degrees above the horizon and turn is how far round from due south the camera stands, towards the east.
 */
function lookAt(option: string | null) {
    const [x, z, distance, tilt, turn] = (option ?? '').split(',').map(Number);
    return Number.isFinite(x) && Number.isFinite(z) && distance > 0
        ? {
              x,
              z,
              distance,
              tilt: Number.isFinite(tilt) ? tilt : undefined,
              turn: Number.isFinite(turn) ? turn : undefined,
          }
        : undefined;
}
