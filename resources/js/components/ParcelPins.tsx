import { router } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import type { LiveCity } from '../engine/liveCity';
import { dough, words } from '../support/terms';
import { colourOf } from '../support/trades';
import type { Holding, Pin } from '../types';

/** Pins are drawn for parcels nearer the camera than this, and the nearest few of those. */
const IN_SIGHT_M = 1500;
const PRICED_WITHIN_M = 520;
const MOST = 140;
/** With the camera still, pins are only looked at again this often, for the rings of custom. */
const STILL_REFRESH_MS = 500;

const LOOKS: Record<Holding, string> = {
    free: 'bg-paper text-ink ring-rose',
    mine: 'bg-gold text-ink ring-paper',
    taken: 'bg-ink/80 text-paper/80 ring-paper/30',
};

// The ring of custom is the button's outline, so the keyboard's place is marked by a second ring outside its own.
const PIN =
    'pointer-events-auto absolute top-0 left-0 cursor-pointer rounded-full will-change-transform font-mono text-[11px] leading-none font-medium tabular-nums shadow-[0_2px_10px_rgba(27,21,48,0.55)] ring-offset-night focus-visible:ring-4 focus-visible:ring-paper focus-visible:ring-offset-2';

/** One button of the pool, and what was last written to it: nothing is written twice. */
interface Slot {
    button: HTMLButtonElement;
    shown: boolean;
    pin?: Pin;
    priced: boolean;
    chosen: boolean;
    ring: number;
    trade: string | null;
    /** Tenths of a pixel. */
    x: number;
    y: number;
    z: number;
}

const says = (pin: Pin): string =>
    `Parcel ${pin.number}, ${pin.holding === 'free' ? `to let at ${pin.rent} a day` : pin.holding === 'mine' ? 'leased by you' : 'leased'}`;

/** Whether two pins would be drawn alike, whichever page sent them. */
const alike = (a: Pin | undefined, b: Pin): boolean =>
    a === b ||
    (a !== undefined &&
        a.id === b.id &&
        a.number === b.number &&
        a.holding === b.holding &&
        a.shop === b.shop &&
        a.rent === b.rent);

/**
 * A pin over every parcel in sight. The pins follow the camera every frame, so they are moved by
 * hand rather than through React, and a frame in which nothing changed touches nothing.
 */
export default function ParcelPins({ city, pins, selected }: { city: LiveCity; pins: Pin[]; selected?: number }) {
    const layer = useRef<HTMLDivElement>(null);
    const latest = useRef({ pins, selected });
    latest.current = { pins, selected };

    useEffect(() => {
        const sheet = layer.current!;
        const pool: Slot[] = [];
        const anchors = city.parcelAnchors;
        const seen = new Float32Array(16);
        // Where each pin fell on the screen, by its place in `pins`, and those in sight, nearest first.
        let xs = new Float32Array(0);
        let ys = new Float32Array(0);
        let depths = new Float32Array(0);
        let inSight = new Int32Array(0);
        const nearestFirst = (a: number, b: number) => depths[a] - depths[b];
        const labels = new Map<Pin, string>();
        const rings = new Map<number, number>();
        let drawnPins: Pin[] | undefined;
        let drawnSelected: number | undefined;
        let refreshed = 0;
        let frame = 0;

        // Asking an element its size makes the browser lay the page out, so it is asked when it changes.
        let width = sheet.clientWidth;
        let height = sheet.clientHeight;
        let resized = true;
        const sizes = new ResizeObserver(([entry]) => {
            width = entry.contentRect.width;
            height = entry.contentRect.height;
            resized = true;
        });
        sizes.observe(sheet);

        const labelOf = (pin: Pin): string => {
            let label = labels.get(pin);
            if (label === undefined) {
                label = pin.shop ? words(pin.shop) : pin.holding === 'mine' ? 'Yours' : dough(pin.rent);
                labels.set(pin, label);
            }
            return label;
        };

        // A trading shop wears its custom: the brisker the trade just now, the wider the ring.
        const ringOf = (pin: Pin, afresh: boolean): number => {
            if (!pin.trade) {
                return 0;
            }
            let ring = afresh ? undefined : rings.get(pin.number);
            if (ring === undefined) {
                ring = Math.round(Math.min(12, Math.sqrt(city.customersAMinute(pin.number) ?? 0) * 0.9));
                rings.set(pin.number, ring);
            }
            return ring;
        };

        const wear = (slot: Slot, pin: Pin, ring: number) => {
            if (slot.ring !== ring || slot.trade !== pin.trade) {
                slot.ring = ring;
                slot.trade = pin.trade;
                slot.button.style.outline = pin.trade && ring > 0 ? `${ring}px solid ${colourOf(pin.trade)}88` : '';
            }
        };

        const slotAt = (index: number): Slot => {
            let slot = pool[index];
            if (!slot) {
                const button = document.createElement('button');
                button.type = 'button';
                button.hidden = true;
                button.style.outlineOffset = '2px';
                sheet.append(button);
                slot = { button, shown: false, priced: false, chosen: false, ring: 0, trade: null, x: 0, y: 0, z: 0 };
                pool[index] = slot;
            }
            return slot;
        };

        const draw = (now: number) => {
            frame = requestAnimationFrame(draw);
            const viewpoint = city.viewpoint();
            if (!viewpoint) {
                return;
            }
            const m = viewpoint.viewProj;
            const { pins, selected } = latest.current;

            // Writing a style, even an unchanged one, makes the browser lay the page out again, which
            // is felt everywhere else on it. A camera at rest moves no pins.
            const dealt = drawnPins !== pins;
            let moved = dealt || drawnSelected !== selected || resized;
            for (let index = 0; index < 16; index++) {
                moved ||= seen[index] !== m[index];
                seen[index] = m[index];
            }
            const due = now - refreshed >= STILL_REFRESH_MS;
            if (!moved && !due) {
                return;
            }
            if (due) {
                refreshed = now;
            }
            if (!moved) {
                for (const slot of pool) {
                    if (slot.shown && slot.pin) {
                        wear(slot, slot.pin, ringOf(slot.pin, true));
                    }
                }
                return;
            }
            resized = false;
            drawnPins = pins;
            drawnSelected = selected;
            if (dealt) {
                labels.clear();
                rings.clear();
                if (xs.length < pins.length) {
                    xs = new Float32Array(pins.length);
                    ys = new Float32Array(pins.length);
                    depths = new Float32Array(pins.length);
                    inSight = new Int32Array(pins.length);
                }
            }

            let count = 0;
            for (let index = 0; index < pins.length; index++) {
                const parcel = pins[index].number;
                const x = anchors[parcel * 3];
                const y = anchors[parcel * 3 + 1];
                const z = anchors[parcel * 3 + 2];
                const w = m[3] * x + m[7] * y + m[11] * z + m[15];
                if (!(w >= 1) || (w > IN_SIGHT_M && parcel !== selected)) {
                    continue;
                }
                const sx = ((m[0] * x + m[4] * y + m[8] * z + m[12]) / w / 2 + 0.5) * width;
                const sy = (0.5 - (m[1] * x + m[5] * y + m[9] * z + m[13]) / w / 2) * height;
                // The title and the menu sit in the top corners, and a pin over either hides it.
                const underTheHeadings = sy < 76 && (sx < 300 || sx > width - 560);
                if (sx > -20 && sx < width + 20 && sy > -20 && sy < height + 20 && !underTheHeadings) {
                    xs[index] = sx;
                    ys[index] = sy;
                    depths[index] = w;
                    inSight[count++] = index;
                }
            }
            inSight.subarray(0, count).sort(nearestFirst);
            count = Math.min(count, MOST);

            for (let place = 0; place < count; place++) {
                const index = inSight[place];
                const pin = pins[index];
                const slot = slotAt(place);
                const chosen = pin.number === selected;
                const priced =
                    (pin.holding !== 'taken' || pin.shop !== null) && (depths[index] < PRICED_WITHIN_M || chosen);

                if (!alike(slot.pin, pin) || slot.priced !== priced || slot.chosen !== chosen) {
                    const { button } = slot;
                    button.className = `${PIN} ${LOOKS[pin.holding]} ${chosen ? 'ring-4' : 'ring-2'} ${priced ? 'px-2 py-1' : 'size-2.5'}`;
                    button.textContent = priced ? labelOf(pin) : '';
                    if (slot.pin?.id !== pin.id) {
                        button.dataset.parcel = String(pin.id);
                    }
                    button.setAttribute('aria-label', says(pin));
                    slot.priced = priced;
                    slot.chosen = chosen;
                }
                slot.pin = pin;
                wear(slot, pin, ringOf(pin, due));

                const x = Math.round(xs[index] * 10);
                const y = Math.round(ys[index] * 10);
                const z = chosen ? MOST : MOST - place;
                if (slot.z !== z) {
                    slot.z = z;
                    slot.button.style.zIndex = String(z);
                }
                if (slot.x !== x || slot.y !== y) {
                    slot.x = x;
                    slot.y = y;
                    slot.button.style.transform = `translate(${x / 10}px, ${y / 10}px) translate(-50%, -50%)`;
                }
                if (!slot.shown) {
                    slot.shown = true;
                    slot.button.hidden = false;
                }
            }
            // A pin out of sight is hidden outright, which also takes it out of the keyboard's way.
            for (let place = count; place < pool.length; place++) {
                const slot = pool[place];
                if (slot.shown) {
                    slot.shown = false;
                    slot.button.hidden = true;
                }
            }
        };

        frame = requestAnimationFrame(draw);

        return () => {
            cancelAnimationFrame(frame);
            sizes.disconnect();
            pool.forEach((slot) => slot.button.remove());
        };
    }, [city]);

    return (
        <div
            ref={layer}
            className="pointer-events-none absolute inset-0 isolate overflow-hidden"
            onClick={(event) => {
                const parcel = (event.target as HTMLElement).dataset.parcel;
                if (parcel) {
                    router.visit(`/city/parcels/${parcel}`, { preserveState: true });
                }
            }}
        />
    );
}
