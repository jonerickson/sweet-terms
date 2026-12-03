import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

/**
 * A sheet of paper down the right of the city, for whatever the page is about. `lead` sits under
 * the title and stays put; `footer` stays at the bottom, for the one thing to do next.
 */
export default function Panel(props: {
    title: string;
    kicker?: string;
    lead?: ReactNode;
    footer?: ReactNode;
    children: ReactNode;
}) {
    const { title, kicker, lead, footer, children } = props;

    return (
        <aside className="absolute top-20 right-6 bottom-6 flex w-[31rem] max-w-[calc(100vw-3rem)] flex-col overflow-hidden rounded-2xl bg-paper text-ink shadow-panel [contain:layout_paint]">
            <header className="border-b border-ink/10 px-6 pt-5">
                <div className="flex items-start justify-between gap-4">
                    <div className="min-w-0">
                        {kicker && <p className="text-xs font-medium text-rose">{kicker}</p>}
                        <h2 className="mt-1.5 font-serif text-[2rem] leading-none italic">{title}</h2>
                    </div>
                    <Link
                        href="/city"
                        preserveState
                        aria-label="Close"
                        className="-mt-1 -mr-2 rounded-full px-2 text-2xl leading-8 text-ink/50 hover:bg-ink/10 hover:text-ink"
                    >
                        ×
                    </Link>
                </div>
                {lead ?? <div className="h-5" />}
            </header>
            <div className="grow overflow-y-auto overscroll-contain px-6 py-5">{children}</div>
            {footer && (
                <footer className="border-t border-ink/10 bg-paper px-6 py-3.5 shadow-[0_-8px_24px_rgba(58,42,37,0.08)]">
                    {footer}
                </footer>
            )}
        </aside>
    );
}
