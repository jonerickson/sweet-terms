import { type KeyboardEvent, useState } from 'react';

import { Money } from '../../components/Books';
import { Desk, SignBar } from '../../components/Desk';
import Held from '../../components/Held';
import Panel from '../../components/Panel';
import ProspectOfTheParcel from '../../components/Prospect';
import Standing from '../../components/Standing';
import { FitOut, Pulse, Trading } from '../../components/Trading';
import { words } from '../../support/terms';
import { colourOf } from '../../support/trades';
import type { Holding, ParcelProps } from '../../types';

type Leaf = 'trade' | 'books' | 'lease' | 'street' | 'deal';

const LEAVES: Record<Holding, [Leaf, string][]> = {
    mine: [
        ['trade', 'Trade'],
        ['books', 'Books'],
        ['lease', 'Lease'],
    ],
    free: [
        ['street', 'The street'],
        ['deal', 'The deal'],
    ],
    taken: [],
};

const tabOf = (leaf: Leaf) => `parcel-tab-${leaf}`;
const LEAF_PANEL = 'parcel-leaf';

/**
 * A parcel's file. The head says where things stand in three figures, the leaves under it keep
 * running the shop, reading its books and minding the lease apart, and the foot holds whatever
 * moves money next.
 */
export default function Parcel(props: ParcelProps) {
    const { parcel, holding, tenant, lease, shop, books, prospect } = props;
    const leaves = holding === 'free' && !props.lettable ? [] : LEAVES[holding];
    // The page stays mounted from one parcel to the next, so the leaf chosen belongs to a parcel.
    const [chosen, setChosen] = useState<{ file: string; leaf: Leaf }>();
    const file = `${parcel.id}:${holding}`;
    const leaf = chosen?.file === file ? chosen.leaf : leaves[0]?.[0];
    const colour = shop ? colourOf(shop.concept) : 'var(--color-ink)';

    // Tabs are one stop for the keyboard, and the arrows move between them.
    const turnTo = (event: KeyboardEvent<HTMLButtonElement>, from: number) => {
        const to = { ArrowRight: from + 1, ArrowLeft: from - 1, Home: 0, End: leaves.length - 1 }[event.key];
        if (to === undefined) {
            return;
        }
        event.preventDefault();
        const [next] = leaves[(to + leaves.length) % leaves.length];
        setChosen({ file, leaf: next });
        document.getElementById(tabOf(next))?.focus();
    };

    return (
        <Panel
            kicker={`№ ${parcel.number}, ${words(parcel.tier).toLowerCase()}`}
            title={shop ? words(shop.concept) : words(parcel.kind)}
            lead={
                <>
                    <p className="mt-1.5 text-sm text-ink/70">
                        {holding === 'mine'
                            ? `Your ${words(parcel.kind).toLowerCase()}, let by ${words(parcel.landlord)}`
                            : holding === 'taken'
                              ? `Leased to ${tenant}`
                              : `To let by ${words(parcel.landlord)}`}
                    </p>
                    <Standing {...props} />
                    {leaves.length > 0 ? (
                        <div role="tablist" aria-label="This parcel’s file" className="mt-4 flex gap-6">
                            {leaves.map(([key, name], place) => (
                                <button
                                    key={key}
                                    id={tabOf(key)}
                                    type="button"
                                    role="tab"
                                    aria-selected={leaf === key}
                                    aria-controls={LEAF_PANEL}
                                    tabIndex={leaf === key ? 0 : -1}
                                    onClick={() => setChosen({ file, leaf: key })}
                                    onKeyDown={(event) => turnTo(event, place)}
                                    className={`-mb-px cursor-pointer border-b-2 pb-2.5 text-sm font-medium ${leaf === key ? 'border-rose text-ink' : 'border-transparent text-ink/50 hover:text-ink'}`}
                                >
                                    {name}
                                </button>
                            ))}
                        </div>
                    ) : (
                        <div className="h-5" />
                    )}
                </>
            }
            footer={
                holding === 'free' && props.lettable ? (
                    <SignBar {...props} />
                ) : shop ? (
                    <Pulse parcel={parcel.number} colour={colour} />
                ) : undefined
            }
        >
            {holding === 'taken' && <p className="text-sm">It comes back on the market when their term runs out.</p>}
            {holding === 'free' && !props.lettable && (
                <p className="text-sm">
                    Offices, warehouses and yards are let from a later season. For now they are only to look at.
                </p>
            )}

            {leaf && (
                <div role="tabpanel" id={LEAF_PANEL} aria-labelledby={tabOf(leaf)}>
                    {leaf === 'trade' &&
                        (shop ? (
                            <Trading key={parcel.id} {...props} shop={shop} colour={colour} />
                        ) : (
                            <FitOut key={parcel.id} {...props} />
                        ))}
                    {leaf === 'books' && books && <Money books={books} />}
                    {leaf === 'lease' && lease && <Held lease={lease} parcel={parcel} />}
                    {leaf === 'street' && prospect && <ProspectOfTheParcel parcel={parcel} prospect={prospect} />}
                    {/* Remounting on a new answer puts the landlord's latest terms into the editor. */}
                    {leaf === 'deal' && <Desk key={`${parcel.id}:${props.offers_left}`} {...props} />}
                </div>
            )}
        </Panel>
    );
}
