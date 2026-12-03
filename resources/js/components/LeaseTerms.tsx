import { temperOf } from '../support/landlords';
import { FIXED_RISE_PERCENT, type Terms, dough, words } from '../support/terms';

/** A lease's terms as one sentence. */
export function TermsInBrief({ terms }: { terms: Terms }) {
    const extras = [
        terms.free_days > 0 && `${terms.free_days} days free`,
        terms.allowance > 0 && `${dough(terms.allowance)} towards fitting out`,
        terms.renewal && 'an option to renew',
    ].filter(Boolean);

    return (
        <p className="mt-1 text-sm">
            {terms.years} {terms.years === 1 ? 'year' : 'years'} at <strong>{dough(terms.rent)}</strong> a day, rising{' '}
            {terms.escalation === 'fixed' ? `${FIXED_RISE_PERCENT}% a year` : 'with the city’s rents'}
            {extras.length > 0 ? `, with ${extras.join(', ')}` : ''}.
        </p>
    );
}

/** Who lets the parcel and how they bargain, at the foot of a lease. */
export function Landlord({ landlord }: { landlord: string }) {
    return (
        <div className="mt-6 border-t border-ink/10 pt-4">
            <p className="font-serif text-xl italic">{words(landlord)}</p>
            <p className="mt-1 text-sm text-ink/75">{temperOf(landlord)}</p>
        </div>
    );
}
