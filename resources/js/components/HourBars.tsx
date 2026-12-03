import { DAYPARTS, FIRST_HOUR, HOURS_FROM_SIX, clock, isOpen, spacedClock } from '../support/day';

/** Every chart in a panel is drawn this wide and scaled to fit. */
export const CHART_WIDTH = 352;
const SLOT = CHART_WIDTH / 24;

/**
 * A count for each hour of the day as bars, starting at six. `values` are by the hour of the clock.
 * `staffed` shades the parts of the day a shop is open for, and `axis` names every sixth hour.
 */
export default function HourBars(props: {
    values: readonly number[];
    label: string;
    height: number;
    /** How far short of the top the tallest bar stops. */
    headroom: number;
    /** Any CSS colour; the ink of the page if none is given. */
    fill?: string;
    opacity?: number;
    staffed?: number;
    axis?: boolean;
    className?: string;
}) {
    const { values, label, height, headroom, fill, opacity = 1, staffed, axis, className } = props;
    const most = Math.max(1, ...values);
    const floor = axis ? height + 0.5 : height - 0.5;

    return (
        <svg
            viewBox={`0 0 ${CHART_WIDTH} ${axis ? height + 12 : height}`}
            className={className}
            role="img"
            aria-label={label}
        >
            {staffed !== undefined &&
                DAYPARTS.map((part, index) => (
                    <rect
                        key={part.name}
                        x={((part.first - FIRST_HOUR + 24) % 24) * SLOT}
                        y={0}
                        width={part.run * SLOT - 2}
                        height={height}
                        rx={3}
                        className="fill-ink"
                        opacity={isOpen(staffed, index) ? 0.07 : 0}
                    />
                ))}
            {HOURS_FROM_SIX.map((hour, index) => {
                const count = values[hour] ?? 0;
                const tall = (count / most) * (height - headroom);
                return (
                    <g key={hour}>
                        <rect
                            x={index * SLOT + 1.5}
                            y={height - tall}
                            width={SLOT - 5}
                            height={tall}
                            rx={1.5}
                            fill={fill}
                            className={fill ? undefined : 'fill-ink'}
                            opacity={opacity}
                        >
                            <title>{`${axis ? spacedClock(hour) : clock(hour)}: ${count.toLocaleString()}`}</title>
                        </rect>
                        {axis && hour % 6 === 0 && (
                            <text
                                x={index * SLOT + 1.5}
                                y={height + 10}
                                fontSize={9}
                                className="fill-ink"
                                opacity={0.6}
                            >
                                {hour === 0 ? 'midnight' : hour === 12 ? 'noon' : spacedClock(hour)}
                            </text>
                        )}
                    </g>
                );
            })}
            <line x1={0} x2={CHART_WIDTH} y1={floor} y2={floor} className="stroke-ink" strokeOpacity={0.3} />
        </svg>
    );
}
