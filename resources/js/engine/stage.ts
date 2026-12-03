import { useSyncExternalStore } from 'react';

import { heldDay } from '../support/day';
import type { Quality } from './cityScene';
import type { LiveCity, LiveCityOptions, LiveCityStats } from './liveCity';
import { santaIsOut } from './santa';

interface Stage {
    city: LiveCity | null;
    stats: LiveCityStats | null;
    failure: string | null;
}

/**
 * The one running city, kept outside React so that it outlives every page drawn over it. Read it
 * through the hooks below, each of which wakes its component only when its own part changes: the
 * figures change twice a second, and the city itself almost never.
 */
let current: Stage = { city: null, stats: null, failure: null };
const listeners = new Set<() => void>();

const set = (change: Partial<Stage>) => {
    current = { ...current, ...change };
    listeners.forEach((listener) => listener());
};

const EMPTY: Stage = { city: null, stats: null, failure: null };

function subscribe(listener: () => void): () => void {
    listeners.add(listener);
    return () => listeners.delete(listener);
}

const nothing = () => null;
const theCity = () => current.city;
const theFailure = () => current.failure;
const theStats = () => current.stats;

export const useCity = (): LiveCity | null => useSyncExternalStore(subscribe, theCity, nothing);

/** Why the city could not open, or why it has since stopped. */
export const useFailure = (): string | null => useSyncExternalStore(subscribe, theFailure, nothing);

/** Every figure the city reports, afresh twice a second: for what shows many of them at once. */
export const useCityStats = (): LiveCityStats | null => useSyncExternalStore(subscribe, theStats, nothing);

/** One thing read from the city's figures. `read` must return a plain value; the component wakes when it changes. */
export function useCityStat<T extends string | number | boolean>(read: (stats: LiveCityStats) => T): T | null {
    return useSyncExternalStore(subscribe, () => (current.stats ? read(current.stats) : null), nothing);
}

/** Start the city on a canvas. The returned function stops it and gives the GPU back. */
export function raiseCurtain(canvas: HTMLCanvasElement, query: URLSearchParams, qualities: readonly Quality[]) {
    let cancelled = false;
    const leaving = new AbortController();
    const options: LiveCityOptions & { onFailure?: (message: string) => void } = {
        day: heldDay(query),
        quality: qualities.find((tier) => tier === query.get('quality')),
        look: lookAt(query.get('look')),
        timers: query.has('timers'),
        santa: santaIsOut(query),
        leaving: leaving.signal,
        // A city that opened can still be lost: the GPU taken away, or the feed gone for good.
        onFailure: (message) => {
            if (!leaving.signal.aborted) {
                set({ failure: message });
            }
        },
    };

    import('./liveCity')
        .then(({ runLiveCity }) => runLiveCity(canvas, (stats) => set({ stats }), options))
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
