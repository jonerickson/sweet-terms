/** The parts of the day a shop is staffed by, in the simulation's order: one bit of a shop's hours each. */
export const DAYPARTS = [
    { name: 'Morning', first: 6, run: 5 },
    { name: 'Midday', first: 11, run: 4 },
    { name: 'Evening', first: 15, run: 6 },
    { name: 'Night', first: 21, run: 9 },
] as const;

/** Charts of the day start at six, so that the night is one run and not two halves. */
export const FIRST_HOUR = 6;

/** The hours of a day in the order the charts draw them. */
export const HOURS_FROM_SIX: readonly number[] = Array.from({ length: 24 }, (_, index) => (index + FIRST_HOUR) % 24);

export const isOpen = (hours: number, part: number): boolean => (hours & (1 << part)) !== 0;

export const partsOpen = (hours: number): number => DAYPARTS.filter((_, part) => isOpen(hours, part)).length;

/** “6am”, “3pm”. */
export const clock = (hour: number): string => `${hour % 12 || 12}${hour < 12 ? 'am' : 'pm'}`;

/** “6 am”, “3 pm”. */
export const spacedClock = (hour: number): string => `${hour % 12 || 12} ${hour < 12 ? 'am' : 'pm'}`;

/** A run of hours said shortly: “6–11am”, “11am–3pm”. */
export const span = (from: number, to: number): string =>
    from < 12 === to < 12 && from < to ? `${from % 12 || 12}–${clock(to)}` : `${clock(from)}–${clock(to)}`;

export const spanOf = (part: (typeof DAYPARTS)[number]): string => span(part.first, (part.first + part.run) % 24);

/** The city's day as a clock face, with midnight at 0 and noon at 0.5. */
export function clockTime(day: number): string {
    const minutes = Math.floor((((day % 1) + 1) % 1) * 24 * 60);
    const hour = Math.floor(minutes / 60);
    return `${hour % 12 || 12}:${String(minutes % 60).padStart(2, '0')} ${hour < 12 ? 'am' : 'pm'}`;
}

/** `?day=0.7` holds the light at one moment. Anything that is not a number holds nothing. */
export function heldDay(query: URLSearchParams): number | undefined {
    const asked = query.get('day')?.trim();
    const day = asked ? Number(asked) : NaN;
    return Number.isFinite(day) ? day : undefined;
}
