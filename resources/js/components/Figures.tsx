import type { ReactNode } from 'react';

import type { Tone } from '../support/terms';

export const TONES: Record<Tone, string> = { good: 'text-leaf', bad: 'text-alarm' };

/** A strip of up to three figures to hold in the head. */
export function Figures({ children, className = 'mt-4' }: { children: ReactNode; className?: string }) {
    return <dl className={`grid grid-cols-3 divide-x divide-ink/10 rounded-xl bg-ink/5 ${className}`}>{children}</dl>;
}

/** One figure of a strip. `airy` gives it the room a note under it needs. */
export function Stat(props: {
    label: string;
    value: string;
    unit?: string;
    note?: string;
    tone?: Tone;
    airy?: boolean;
}) {
    const { label, value, unit, note, tone, airy } = props;

    return (
        <div className={airy ? 'px-3 py-3' : 'px-3 py-2.5'}>
            <dt className={`text-[0.7rem] text-ink/60 ${airy ? 'leading-tight' : ''}`}>{label}</dt>
            <dd
                className={`font-mono text-lg leading-none tabular-nums ${airy ? 'mt-1.5' : 'mt-1'} ${tone ? TONES[tone] : ''}`}
            >
                {value}
                {unit && <span className="ml-1 font-sans text-[0.7rem] text-ink/60">{unit}</span>}
            </dd>
            {note && <dd className="mt-1.5 text-[0.65rem] leading-tight text-ink/60">{note}</dd>}
        </div>
    );
}

/** A name and what it comes to, for a `dl` laid out as a grid of two columns. `plain` is for words, not figures. */
export function Row({ label, plain, children }: { label: ReactNode; plain?: boolean; children: ReactNode }) {
    return (
        <>
            <dt className="text-ink/60">{label}</dt>
            <dd className={plain ? 'text-right' : 'text-right font-mono tabular-nums'}>{children}</dd>
        </>
    );
}
