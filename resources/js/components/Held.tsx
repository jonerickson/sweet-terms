import { useForm } from '@inertiajs/react';

import { DAY_MS, daysSince, deadline, shortDate, useNow } from '../support/dates';
import { DAYS_PER_YEAR, dough, rentOn } from '../support/terms';
import type { Lease, ParcelSummary } from '../types';
import Errors from './Errors';
import { Row } from './Figures';
import { Landlord, TermsInBrief } from './LeaseTerms';

/** A lease being lived in: how far along its term it is, what it costs, and the option to renew. */
export default function Held({ lease, parcel }: { lease: Lease; parcel: ParcelSummary }) {
    const renewal = useForm({});
    const now = useNow();
    const open = lease.renew_by !== null && Date.parse(lease.renew_by) > now;
    const [start, end] = [Date.parse(lease.starts_at), Date.parse(lease.ends_at)];
    const term = Math.max(1, end - start);
    const along = (moment: number) => `${Math.min(100, Math.max(0, ((moment - start) / term) * 100))}%`;
    const day = daysSince(start, now);
    const years = Array.from({ length: Math.max(0, lease.terms.years - 1) }, (_, year) => year + 1);
    const lastRent = dough(rentOn(lease.terms, lease.terms.years * DAYS_PER_YEAR - 1));

    return (
        <section>
            <TermsInBrief terms={lease.terms} />

            <div className="mt-6" aria-hidden>
                <div className="relative h-2.5 rounded-full bg-ink/10">
                    <div className="absolute inset-y-0 left-0 rounded-full bg-ink" style={{ width: along(now) }} />
                    {years.map((year) => (
                        <span
                            key={year}
                            className="absolute inset-y-0 w-0.5 bg-paper"
                            style={{ left: along(start + year * DAYS_PER_YEAR * DAY_MS) }}
                        />
                    ))}
                    {lease.renew_by && !lease.renewed_at && (
                        <span
                            className="absolute -top-1 size-4.5 -translate-x-1/2 rounded-full border-2 border-paper bg-[#8E7CFF]"
                            style={{ left: along(Date.parse(lease.renew_by)) }}
                        />
                    )}
                </div>
                <div className="mt-1.5 flex justify-between text-xs text-ink/60">
                    <span>Signed {shortDate(start)}</span>
                    <span>
                        {lease.renewed_at ? 'Renews' : 'Ends'} {shortDate(end)}
                    </span>
                </div>
            </div>

            <dl className="mt-5 grid grid-cols-2 gap-y-2 text-sm">
                <Row label="Day of the term">
                    {day + 1} of {lease.terms.years * DAYS_PER_YEAR}
                </Row>
                <Row label="Rent today">{day < lease.terms.free_days ? 'Free' : dough(rentOn(lease.terms, day))}</Row>
                <Row label="Rent in the last year">{lastRent}</Row>
                <Row label="Deposit held">{dough(lease.deposit)}</Row>
            </dl>

            {lease.renewed_at ? (
                <p className="mt-5 rounded-xl bg-lilac px-4 py-3 text-sm">
                    Renewed. When this term runs out another begins, at {lastRent} a day.
                </p>
            ) : (
                lease.renew_by && (
                    <div className="mt-5 rounded-xl bg-lilac px-4 py-3 text-sm">
                        {open ? (
                            <>
                                <p>
                                    Your option to renew is open until {deadline(lease.renew_by)}, the violet mark
                                    above. Miss it and the parcel goes back on the market.
                                </p>
                                <Errors errors={renewal.errors} className="mt-2" />
                                <button
                                    type="button"
                                    disabled={renewal.processing}
                                    onClick={() =>
                                        renewal.post(`/city/parcels/${parcel.id}/renewal`, { preserveState: true })
                                    }
                                    className="mt-3 cursor-pointer rounded-full bg-ink px-4 py-2 font-medium text-paper hover:bg-night disabled:opacity-50"
                                >
                                    Take up the option
                                </button>
                            </>
                        ) : (
                            <p>The option to renew has lapsed. This lease ends with its term.</p>
                        )}
                    </div>
                )
            )}

            <Landlord landlord={parcel.landlord} />
            <p className="mt-4 text-xs text-ink/60">
                Rent is collected once a real day. A lease year passes every {DAYS_PER_YEAR} days.
            </p>
        </section>
    );
}
