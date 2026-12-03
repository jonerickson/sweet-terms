import { Link } from '@inertiajs/react';

import { TONES } from '../../components/Figures';
import Panel from '../../components/Panel';
import { plainDate } from '../../support/dates';
import { LEASE_CAP, type Terms, dough, effectiveRent, signed, toneOf, words } from '../../support/terms';

interface Lease {
    id: number;
    status: 'active' | 'ended';
    terms: Terms;
    ends_at: string;
    parcel: { id: number; number: number; kind: string; tier: string };
}

interface Entry {
    id: number;
    reason: string;
    amount: number;
    balance: number;
    created_at: string;
}

interface Shop {
    lease_id: number;
    concept: string;
    visits: number;
}

interface Props {
    leases: Lease[];
    shops: Shop[];
    ledger: Entry[];
    /** For each running lease, what each of the last fourteen days left it with, oldest first. */
    nets: [number, number[]][];
}

export default function Show({ leases, shops, ledger, nets }: Props) {
    const netsOf = (lease: Lease) => nets.find(([id]) => id === lease.id)?.[1];
    const shopOf = (lease: Lease) => shops.find((shop) => shop.lease_id === lease.id);
    const held = leases.filter((lease) => lease.status === 'active');

    return (
        <Panel kicker={`${held.length} of ${LEASE_CAP} leases`} title="Your portfolio">
            {held.length === 0 && (
                <p className="text-sm text-ink/75">
                    You hold no leases yet. Zoom into the city, pick a pin and see what its landlord is asking.
                </p>
            )}
            <ul className="flex flex-col gap-2">
                {leases.map((lease) => (
                    <li key={lease.id}>
                        <Link
                            href={`/city/parcels/${lease.parcel.id}`}
                            preserveState
                            className={`block rounded-xl bg-ink/5 p-4 hover:bg-ink/10 ${lease.status === 'ended' ? 'opacity-55' : ''}`}
                        >
                            <div className="flex items-baseline justify-between">
                                <span className="font-serif text-lg italic">
                                    {words(shopOf(lease)?.concept ?? lease.parcel.kind)} № {lease.parcel.number}
                                </span>
                                <span className="font-mono text-sm tabular-nums">
                                    {dough(effectiveRent(lease.terms))} / day
                                </span>
                            </div>
                            <p className="text-xs text-ink/60">
                                {words(lease.parcel.tier)} ·{' '}
                                {lease.status === 'ended' ? 'ended' : `until ${plainDate(lease.ends_at)}`}
                                {lease.status === 'active' &&
                                    (shopOf(lease)
                                        ? ` · ${shopOf(lease)!.visits.toLocaleString()} customers to bank`
                                        : ' · empty: open a shop')}
                            </p>
                            {netsOf(lease)?.some((net) => net !== 0) && <Fortnight nets={netsOf(lease)!} />}
                        </Link>
                    </li>
                ))}
            </ul>

            {ledger.length > 0 && (
                <>
                    <h3 className="mt-8 font-serif text-xl italic">Ledger</h3>
                    <div className="mt-2 rounded-xl bg-ink/5 px-4 py-2">
                        <table className="w-full text-sm">
                            <tbody>
                                {ledger.map((entry) => (
                                    <tr key={entry.id} className="border-b border-ink/10 last:border-b-0">
                                        <td className="py-1.5">{words(entry.reason)}</td>
                                        <td className="py-1.5 text-xs text-ink/60">{plainDate(entry.created_at)}</td>
                                        <td
                                            className={`py-1.5 text-right font-mono tabular-nums ${TONES[toneOf(entry.amount)]}`}
                                        >
                                            {signed(entry.amount)}
                                        </td>
                                        <td className="py-1.5 text-right font-mono text-ink/60 tabular-nums">
                                            {dough(entry.balance)}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                </>
            )}
        </Panel>
    );
}

/** A lease's last fourteen days as marks above and below the line, and the week's sum. */
function Fortnight({ nets }: { nets: number[] }) {
    const most = Math.max(1, ...nets.map(Math.abs));
    const week = nets.slice(-7).reduce((sum, net) => sum + net, 0);

    return (
        <div className="mt-2 flex items-center justify-between gap-4">
            <svg viewBox="0 0 140 28" className="h-7 w-36" role="img" aria-label="What each of the last 14 days left">
                <line x1={0} x2={140} y1={14} y2={14} className="stroke-ink" strokeOpacity={0.25} />
                {nets.map((net, day) => {
                    const tall = (Math.abs(net) / most) * 13;
                    return (
                        <rect
                            key={day}
                            x={day * 10 + 1.5}
                            y={net < 0 ? 14 : 14 - tall}
                            width={7}
                            height={tall}
                            rx={1.5}
                            className={net < 0 ? 'fill-alarm' : 'fill-leaf'}
                        />
                    );
                })}
            </svg>
            <span className={`font-mono text-xs tabular-nums ${TONES[toneOf(week)]}`}>{signed(week)} this week</span>
        </div>
    );
}
