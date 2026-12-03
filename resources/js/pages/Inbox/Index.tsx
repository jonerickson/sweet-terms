import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import CityLayout, { Panel } from '../../layouts/CityLayout';
import { dough } from '../../support/terms';

type Kind = 'in_the_red' | 'option_open' | 'lease_ending' | 'empty_parcel' | 'counter_waiting';

interface Note {
    kind: Kind;
    parcel_id: number | null;
    parcel_number: number | null;
    due: string | null;
    urgent: boolean;
}

interface Report {
    takings: number;
    costs: number;
    wages: number;
    rent: number;
    other: number;
    net: number;
}

const WORDS: Record<Kind, { title: string; body: (when: string) => string; paper: string }> = {
    in_the_red: {
        title: 'You are in the red',
        body: () => 'Two closes below zero and the bank steps in. Shut what loses money, or reprice.',
        paper: '#F9C9C4',
    },
    option_open: {
        title: 'Option to renew',
        body: (when) => `Take it up by ${when}, or the lease ends with its term.`,
        paper: '#E6DDF3',
    },
    lease_ending: {
        title: 'Lease ending',
        body: (when) => `It runs out ${when}. The shop shuts and the deposit comes home.`,
        paper: '#FBE3A8',
    },
    empty_parcel: {
        title: 'Nothing trading here',
        body: () => 'Rent goes out every day and nothing comes in. Fit out a shop.',
        paper: '#FBE3A8',
    },
    counter_waiting: {
        title: 'An answer on the table',
        body: () => 'The landlord has replied. Sign it, better it or walk away.',
        paper: '#CFE8D8',
    },
};

const when = (due: string | null) =>
    due ? new Date(due).toLocaleString([], { weekday: 'long', hour: 'numeric', minute: '2-digit' }) : '';

export default function Index({ notes, report }: { notes: Note[]; report: Report }) {
    const urgent = notes.filter((note) => note.urgent).length;

    return (
        <Panel kicker={urgent > 0 ? `${urgent} needing you today` : 'Nothing pressing'} title="Inbox">
            {notes.length === 0 && (
                <p className="text-sm text-[#3A2A25]/75">No dates coming up and nothing standing empty.</p>
            )}
            <ul className="flex flex-col gap-3">
                {notes.map((note, index) => {
                    const words = WORDS[note.kind];
                    const sheet = (
                        <div
                            className="rounded-sm p-4 shadow-[0_3px_10px_rgba(58,42,37,0.18)]"
                            style={{ background: words.paper, rotate: `${((index % 3) - 1) * 0.6}deg` }}
                        >
                            <p className="flex items-baseline justify-between gap-3">
                                <span className="font-serif text-lg italic">{words.title}</span>
                                {note.parcel_number !== null && (
                                    <span className="font-mono text-xs text-[#3A2A25]/60">№ {note.parcel_number}</span>
                                )}
                            </p>
                            <p className="mt-1 text-sm">{words.body(when(note.due))}</p>
                            {note.urgent && (
                                <p className="mt-2 font-mono text-[0.65rem] tracking-widest text-[#B3261E] uppercase">
                                    Today or tomorrow
                                </p>
                            )}
                        </div>
                    );
                    return (
                        <li key={`${note.kind}-${note.parcel_id}`}>
                            {note.parcel_id === null ? (
                                sheet
                            ) : (
                                <Link
                                    href={`/city/parcels/${note.parcel_id}`}
                                    preserveState
                                    className="block hover:brightness-95"
                                >
                                    {sheet}
                                </Link>
                            )}
                        </li>
                    );
                })}
            </ul>

            <h3 className="mt-8 font-serif text-xl italic">The last day’s books</h3>
            <dl className="mt-2 grid grid-cols-2 gap-y-2 text-sm">
                <Line name="Takings" amount={report.takings} />
                <Line name="Stock" amount={report.costs} />
                <Line name="Wages" amount={report.wages} />
                <Line name="Rent" amount={report.rent} />
                {report.other !== 0 && <Line name="Deposits, fit-outs and the rest" amount={report.other} />}
                <dt className="border-t border-[#3A2A25]/15 pt-2 font-medium">Net</dt>
                <dd
                    className={`border-t border-[#3A2A25]/15 pt-2 text-right font-mono font-medium tabular-nums ${report.net < 0 ? 'text-[#B3261E]' : ''}`}
                >
                    {signed(report.net)}
                </dd>
            </dl>
        </Panel>
    );
}

Index.layout = (page: ReactNode) => <CityLayout>{page}</CityLayout>;

const signed = (amount: number) => (amount < 0 ? `−${dough(-amount)}` : dough(amount));

function Line({ name, amount }: { name: string; amount: number }) {
    return (
        <>
            <dt className="text-[#3A2A25]/60">{name}</dt>
            <dd className="text-right font-mono tabular-nums">{signed(amount)}</dd>
        </>
    );
}
