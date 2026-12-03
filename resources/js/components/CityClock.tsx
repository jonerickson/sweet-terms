import { useCity, useCityStat, useFailure } from '../engine/stage';
import { clockTime } from '../support/day';

/** The time in the city and who is in it: the line under its name, and the only part of the heading that moves. */
export default function CityClock() {
    const failure = useFailure();
    const opened = useCity() !== null;
    const reading = useCityStat(
        (stats) =>
            `${clockTime(stats.day)} · ${stats.citizens.toLocaleString()} citizens${stats.status === 'live' ? '' : ` · ${stats.status}`}`,
    );

    return (
        <p className="mt-1 font-mono text-xs tabular-nums" aria-live="polite">
            {failure
                ? `${opened ? 'The city has stopped' : 'Could not open the city'}: ${failure}`
                : (reading ?? 'Opening the city…')}
        </p>
    );
}
