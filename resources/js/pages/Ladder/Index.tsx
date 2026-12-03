import Panel from '../../components/Panel';
import { dough } from '../../support/terms';

interface Rung {
    name: string;
    worth: number;
    shops: number;
    served: number;
    second_batches: number;
    me: boolean;
}

export default function Index({ rungs }: { rungs: Rung[] }) {
    return (
        <Panel kicker={`${rungs.length} ${rungs.length === 1 ? 'player' : 'players'}`} title="The ladder">
            <p className="text-sm text-ink/75">
                Ranked by what each player is worth: Dough in hand plus the deposits their landlords are holding.
            </p>
            <ol className="mt-4 flex flex-col gap-2">
                {rungs.map((rung, place) => (
                    <li
                        key={`${place}-${rung.name}`}
                        className={`flex items-center gap-3 rounded-xl p-3 ${rung.me ? 'bg-gold/30 ring-1 ring-gold' : 'bg-ink/5'}`}
                    >
                        <span className="w-7 text-center font-serif text-xl italic text-ink/60">{place + 1}</span>
                        <span className="min-w-0 flex-1">
                            <span className="block truncate font-medium">
                                {rung.name}
                                {rung.me && <span className="ml-2 text-xs font-normal text-ink/60">you</span>}
                            </span>
                            <span className="block text-xs text-ink/60">
                                {rung.shops} {rung.shops === 1 ? 'shop' : 'shops'} · {rung.served.toLocaleString()}{' '}
                                customers served
                                {rung.second_batches > 0 &&
                                    ` · second batch${rung.second_batches > 1 ? ` ×${rung.second_batches}` : ''}`}
                            </span>
                        </span>
                        <span className="font-mono tabular-nums">{dough(rung.worth)}</span>
                    </li>
                ))}
            </ol>
        </Panel>
    );
}
