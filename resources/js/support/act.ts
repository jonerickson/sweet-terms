import { router } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';

type Method = 'post' | 'put' | 'patch' | 'delete';
type Options = Omit<NonNullable<Parameters<typeof router.visit>[1]>, 'method' | 'data'>;
type Data = NonNullable<NonNullable<Parameters<typeof router.visit>[1]>['data']>;

/**
 * One thing a player does at a time. While a request is on its way `processing` is true and a second
 * `act` is dropped, so a quick second press can neither repeat the first nor be built from props the
 * first is about to replace. `errors` are the server's, by field.
 */
export function useAct() {
    const [processing, setProcessing] = useState(false);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const busy = useRef(false);
    const mounted = useRef(true);

    useEffect(() => {
        mounted.current = true;
        return () => {
            mounted.current = false;
        };
    }, []);

    const act = useCallback((method: Method, url: string, data?: Data, options: Options = {}) => {
        if (busy.current) {
            return;
        }
        busy.current = true;
        setProcessing(true);
        setErrors({});
        router.visit(url, {
            ...options,
            method,
            data,
            onError: (failed) => {
                if (mounted.current) {
                    setErrors(
                        Object.fromEntries(Object.entries(failed).map(([field, message]) => [field, String(message)])),
                    );
                }
                options.onError?.(failed);
            },
            onFinish: (visit) => {
                busy.current = false;
                if (mounted.current) {
                    setProcessing(false);
                }
                options.onFinish?.(visit);
            },
        });
    }, []);

    return { act, processing, errors };
}
