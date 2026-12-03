import { useEffect, useState } from 'react';

export const DAY_MS = 86_400_000;

const DEADLINE = new Intl.DateTimeFormat([], { weekday: 'long', hour: 'numeric', minute: '2-digit' });
const SHORT = new Intl.DateTimeFormat([], { month: 'short', day: 'numeric' });
const PLAIN = new Intl.DateTimeFormat([]);

type Moment = string | number;

/** A date to act by: “Thursday 4:30 PM”. */
export const deadline = (moment: Moment): string => DEADLINE.format(new Date(moment));

/** “Dec 2”. */
export const shortDate = (moment: Moment): string => SHORT.format(new Date(moment));

/** A date as the reader's own country writes it. */
export const plainDate = (moment: Moment): string => PLAIN.format(new Date(moment));

/** Whole days gone since a moment, and never fewer than none. */
export const daysSince = (moment: Moment, now: number): number =>
    Math.max(0, Math.floor((now - new Date(moment).getTime()) / DAY_MS));

/** Days still to run until a moment, a part of a day counting as one. */
export const daysUntil = (moment: Moment, now: number): number =>
    Math.max(0, Math.ceil((new Date(moment).getTime() - now) / DAY_MS));

/** The time, read once on the way in and again every so often, so that rendering never asks the clock. */
export function useNow(everyMs = 60_000): number {
    const [now, setNow] = useState(() => Date.now());
    useEffect(() => {
        const timer = setInterval(() => setNow(Date.now()), everyMs);
        return () => clearInterval(timer);
    }, [everyMs]);
    return now;
}
