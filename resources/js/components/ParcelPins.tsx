import { router } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import type { LiveCity } from '../engine/liveCity';
import { dough, words } from '../support/terms';
import { TRADE_COLOURS, type Trade } from '../support/trades';

export interface Pin {
    id: number;
    number: number;
    rent: number;
    holding: 'free' | 'mine' | 'taken';
    /** What a player trades as here, if anyone does. */
    shop: string | null;
    /** What anyone at all sells here, an independent included. */
    trade: string | null;
    /** The intersection customers arrive at. */
    door: number;
}

/** Pins are drawn for parcels nearer the camera than this, and the nearest few of those. */
const IN_SIGHT_M = 1500;
const PRICED_WITHIN_M = 520;
const MOST = 140;
/** With the camera still, pins are only looked at again this often, for the rings of custom. */
const STILL_REFRESH_MS = 500;

const LOOKS: Record<Pin['holding'], string> = {
    free: 'bg-[#FFF6E9] text-[#3A2A25] ring-[#E0456B]',
    mine: 'bg-[#F2B33D] text-[#3A2A25] ring-[#FFF6E9]',
    taken: 'bg-[#3A2A25]/80 text-[#FFF6E9]/80 ring-[#FFF6E9]/30',
};

/**
 * A pin over every parcel in sight. The pins follow the camera every frame, so they are moved by
 * hand rather than through React.
 */
export default function ParcelPins({ city, pins, selected }: { city: LiveCity; pins: Pin[]; selected?: number }) {
    const layer = useRef<HTMLDivElement>(null);
    const latest = useRef({ pins, selected });
    latest.current = { pins, selected };

    useEffect(() => {
        const pool: HTMLButtonElement[] = [];
        const anchors = city.parcelAnchors;
        const near: { pin: Pin; x: number; y: number; depth: number }[] = [];
        const seen = new Float32Array(18);
        let drawn: typeof latest.current | undefined;
        let refreshed = 0;
        let frame = 0;

        const draw = (now: number) => {
            frame = requestAnimationFrame(draw);
            const viewpoint = city.viewpoint();
            if (!viewpoint || !layer.current) {
                return;
            }
            const { viewProj: m, width, height } = viewpoint;

            // Writing a style, even an unchanged one, makes the browser lay the page out again, which
            // is felt everywhere else on it. A camera at rest moves no pins.
            let moved = drawn?.pins !== latest.current.pins || drawn.selected !== latest.current.selected;
            for (let index = 0; index < 18; index++) {
                const value = index < 16 ? m[index] : index === 16 ? width : height;
                moved ||= seen[index] !== value;
                seen[index] = value;
            }
            if (!moved && now - refreshed < STILL_REFRESH_MS) {
                return;
            }
            drawn = { ...latest.current };
            refreshed = now;

            near.length = 0;
            for (const pin of latest.current.pins) {
                const x = anchors[pin.number * 3];
                const y = anchors[pin.number * 3 + 1];
                const z = anchors[pin.number * 3 + 2];
                const w = m[3] * x + m[7] * y + m[11] * z + m[15];
                if (w < 1 || (w > IN_SIGHT_M && pin.number !== latest.current.selected)) {
                    continue;
                }
                const sx = ((m[0] * x + m[4] * y + m[8] * z + m[12]) / w / 2 + 0.5) * width;
                const sy = (0.5 - (m[1] * x + m[5] * y + m[9] * z + m[13]) / w / 2) * height;
                // The title and the menu sit in the top corners, and a pin over either hides it.
                const underTheHeadings = sy < 76 && (sx < 300 || sx > width - 560);
                if (sx > -20 && sx < width + 20 && sy > -20 && sy < height + 20 && !underTheHeadings) {
                    near.push({ pin, x: sx, y: sy, depth: w });
                }
            }
            near.sort((a, b) => a.depth - b.depth);
            near.length = Math.min(near.length, MOST);

            for (let index = 0; index < Math.max(near.length, pool.length); index++) {
                let button = pool[index];
                const shown = near[index];
                if (!shown) {
                    if (!button.hidden) {
                        button.hidden = true;
                        button.dataset.place = '';
                    }
                    continue;
                }
                if (!button) {
                    button = document.createElement('button');
                    button.type = 'button';
                    layer.current.append(button);
                    pool[index] = button;
                }
                const { pin } = shown;
                const chosen = pin.number === latest.current.selected;
                const priced =
                    (pin.holding !== 'taken' || pin.shop !== null) && (shown.depth < PRICED_WITHIN_M || chosen);
                const label = pin.shop ? words(pin.shop) : pin.holding === 'mine' ? 'Yours' : dough(pin.rent);
                const look = `${pin.holding}${priced ? label : ''}${chosen}`;
                if (button.dataset.look !== look || button.dataset.parcel !== String(pin.id)) {
                    button.dataset.look = look;
                    button.dataset.parcel = String(pin.id);
                    button.className = `pointer-events-auto absolute top-0 left-0 cursor-pointer rounded-full will-change-transform font-mono text-[11px] leading-none font-medium tabular-nums shadow-[0_2px_10px_rgba(27,21,48,0.55)] ${LOOKS[pin.holding]} ${chosen ? 'ring-4' : 'ring-2'} ${priced ? 'px-2 py-1' : 'size-2.5'}`;
                    button.textContent = priced ? label : '';
                    button.setAttribute(
                        'aria-label',
                        `Parcel ${pin.number}, ${pin.holding === 'free' ? `to let at ${pin.rent} a day` : pin.holding === 'mine' ? 'leased by you' : 'leased'}`,
                    );
                }
                // A trading shop wears its custom: the brisker the trade just now, the wider the ring.
                const rate = pin.trade ? (city.customersAMinute(pin.number) ?? 0) : 0;
                const ring = Math.round(Math.min(12, Math.sqrt(rate) * 0.9));
                if (button.dataset.ring !== `${pin.trade}${ring}`) {
                    button.dataset.ring = `${pin.trade}${ring}`;
                    button.style.outline =
                        pin.trade && ring > 0 ? `${ring}px solid ${TRADE_COLOURS[pin.trade as Trade]}88` : '';
                    button.style.outlineOffset = '2px';
                }
                const place = `${chosen ? MOST : MOST - index}|translate(${shown.x.toFixed(1)}px, ${shown.y.toFixed(1)}px) translate(-50%, -50%)`;
                if (button.dataset.place !== place) {
                    button.dataset.place = place;
                    button.hidden = false;
                    button.style.zIndex = place.slice(0, place.indexOf('|'));
                    button.style.transform = place.slice(place.indexOf('|') + 1);
                }
            }
        };
        frame = requestAnimationFrame(draw);

        return () => {
            cancelAnimationFrame(frame);
            pool.forEach((button) => button.remove());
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
