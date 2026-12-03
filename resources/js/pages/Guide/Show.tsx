import type { ReactNode } from 'react';

import Panel from '../../components/Panel';
import { LANDLORDS, LANDLORD_KEYS } from '../../support/landlords';
import {
    DEPOSIT_DAYS,
    FIXED_RISE_PERCENT,
    LEASE_CAP,
    SECOND_BATCH,
    STOCK_PERCENT,
    ROUNDS,
    capitalised,
    dough,
    share,
    spelled,
    words,
} from '../../support/terms';
import { TRADES, TRADE_HOURS } from '../../support/trades';

export default function Show() {
    return (
        <Panel kicker="Five minutes a day" title="How to play">
            <Part title="The goal">
                End up with more Dough than your colleagues. You make it by renting shops for less than they are worth
                and filling them with the right trade.
            </Part>

            <Part title="A turn, start to finish">
                <ol className="list-decimal space-y-1.5 pl-5">
                    <li>Zoom into the city. Every pin is a parcel to let, with its going rent.</li>
                    <li>
                        Pick one and read its landlord. Make up to {spelled(ROUNDS)} offers, or sign what is on the
                        table.
                    </li>
                    <li>Fit out a shop: choose what it sells and how it is priced.</li>
                    <li>
                        Come back tomorrow. Rent goes out and takings come in once a day; your portfolio keeps the
                        ledger.
                    </li>
                </ol>
            </Part>

            <Part title="The lease">
                <dl className="space-y-1.5">
                    <Term name="Term">
                        One lease year is a real week. Longer terms lock in a good rent, or a bad one.
                    </Term>
                    <Term name="Rent">
                        Per day. Watch the effective rent: it is the one number that compares offers.
                    </Term>
                    <Term name="Rises">Fixed {FIXED_RISE_PERCENT}% a year, or with the city’s rents.</Term>
                    <Term name="Free rent">Days at the start with nothing to pay.</Term>
                    <Term name="Fit-out">Dough the landlord hands you on signing.</Term>
                    <Term name="Renewal">
                        The right to the same term again at the rent it ends on. You have to take it up before the last
                        day, on the parcel’s page; miss the date and the lease simply ends. The inbox keeps the date for
                        you.
                    </Term>
                </dl>
            </Part>

            <Part title="The landlords">
                <dl className="space-y-1.5">
                    {LANDLORD_KEYS.map((landlord) => (
                        <Term key={landlord} name={LANDLORDS[landlord].name}>
                            {LANDLORDS[landlord].advice}
                        </Term>
                    ))}
                </dl>
            </Part>

            <Part title="The shop">
                <p>
                    Citizens walk to shops they can reach in about six blocks, and choose by the hour, the distance, the
                    price and their own wallet. Every one who walks through your door is counted.
                </p>
                <p className="mt-2">
                    The lights in the streets are those citizens. A plain one is going home or to work; a coloured one
                    is on its way to a shop, in that trade’s colour. The beam over a shop and the ring round its pin
                    grow with every customer through the door, and the cold glow on the pavements is where people are
                    walking. Open a parcel and only the lights bound for it stay lit.
                </p>
                <dl className="mt-2 space-y-1.5">
                    {TRADES.map((trade) => (
                        <Term key={trade} name={words(trade)}>
                            {TRADE_HOURS[trade].busy}
                        </Term>
                    ))}
                </dl>
                <p className="mt-2">
                    Bargain prices bring everyone in for a little each; fancy prices turn most away and take more from
                    the rest. {capitalised(share(STOCK_PERCENT))} of takings goes on stock. Staff are paid for every
                    part of the day you open, busy or not, so shut for the hours nobody wants what you sell.
                </p>
                <p className="mt-2">
                    A customer is worth the same wherever they shop. A market square earns more only because about five
                    times as many people pass it as a side street. Picked the wrong trade? Shut the shop and fit the
                    parcel out again; the lease runs on.
                </p>
            </Part>

            <Part title="The books, and the street">
                <p>
                    A parcel you hold keeps books: what each of the last fourteen days left you, who passes your door
                    and who comes in at each hour, and what each part of the day earns against its staff. They tell you
                    what happened. What to do about it is yours to decide.
                </p>
                <p className="mt-2">
                    A parcel you are only looking at tells you less: how busy its door is in each part of the day, who
                    trades within six blocks, how its rent sits against the usual, and how the last tenant got on. For a
                    day of its rent a surveyor will count the door for you, hour by hour. Nobody will tell you what a
                    shop there would take.
                </p>
            </Part>

            <Part title="Going under">
                <p>
                    Close two days running below zero and the bank steps in. You keep your busiest shop, hand back every
                    other lease with its deposit, and start again with {dough(SECOND_BATCH)}. It shows on the ladder as
                    a second batch, and nothing else is lost.
                </p>
            </Part>

            <Part title="What works">
                <ul className="list-disc space-y-1.5 pl-5">
                    <li>Start on a side street. A market-square deposit and fit-out will not fit in 10,000.</li>
                    <li>Sell what the neighbours do not. Two bakeries on one corner split the morning.</li>
                    <li>An empty parcel still pays rent, so open the shop the day you sign.</li>
                    <li>Free rent is worth most on a short lease; a low rent is worth most on a long one.</li>
                    <li>Independent shopkeepers trade from parcels nobody has leased. Lease one and they move out.</li>
                </ul>
            </Part>

            <Part title="Rules of the house">
                {capitalised(spelled(LEASE_CAP))} leases at most. The deposit is {spelled(DEPOSIT_DAYS)} days’ rent and
                comes back when the lease ends. The city keeps real time, and its light follows your own clock. Offices,
                warehouses and yards open in a later season.
            </Part>
        </Panel>
    );
}

function Part({ title, children }: { title: string; children: ReactNode }) {
    return (
        <section className="mb-6 text-sm text-ink/85">
            <h3 className="mb-1.5 font-serif text-xl text-ink italic">{title}</h3>
            {children}
        </section>
    );
}

function Term({ name, children }: { name: string; children: ReactNode }) {
    return (
        <div>
            <dt className="inline font-medium text-ink">{name}. </dt>
            <dd className="inline">{children}</dd>
        </div>
    );
}
