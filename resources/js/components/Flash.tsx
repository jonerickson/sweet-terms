import { useEffect, useState } from 'react';

const STAYS_MS = 8000;

/**
 * The notice a page arrives with, pinned up for a few seconds. `posted` is the page's own flash, so
 * that the same words posted twice are shown twice.
 */
export default function Flash({ notice, posted }: { notice?: string; posted: object }) {
    const [taken, setTaken] = useState<object | null>(null);

    useEffect(() => {
        if (notice === undefined) {
            return;
        }
        const timer = setTimeout(() => setTaken(posted), STAYS_MS);
        return () => clearTimeout(timer);
    }, [notice, posted]);

    return (
        <div role="status" className="absolute top-20 left-1/2 -translate-x-1/2">
            {notice !== undefined && taken !== posted && (
                <p className="flex items-center gap-1 rounded-full bg-paper py-1 pr-1.5 pl-5 text-sm font-medium text-ink shadow-notice">
                    {notice}
                    <button
                        type="button"
                        aria-label="Dismiss"
                        onClick={() => setTaken(posted)}
                        className="cursor-pointer rounded-full px-2 text-lg leading-7 font-normal text-ink/50 hover:bg-ink/10 hover:text-ink"
                    >
                        ×
                    </button>
                </p>
            )}
        </div>
    );
}
