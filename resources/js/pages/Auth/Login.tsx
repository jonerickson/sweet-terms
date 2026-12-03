import { router } from '@inertiajs/react';
import type { ReactNode } from 'react';

import CityLayout from '../../layouts/CityLayout';

export default function Login({ dev_sign_in }: { dev_sign_in: boolean }) {
    return (
        <main className="absolute inset-0 flex items-center justify-center bg-[#1B1530]/35">
            <div className="w-[24rem] rounded-2xl bg-[#FFF6E9] p-8 text-center text-[#3A2A25] shadow-[0_18px_60px_rgba(27,21,48,0.65)]">
                <p className="font-mono text-[11px] tracking-widest text-[#E0456B] uppercase">Sweet Terms</p>
                <h2 className="mt-1 font-serif text-4xl italic">Welcome to Crumbtown</h2>
                <p className="mt-3 text-sm text-[#3A2A25]/75">
                    A city of a hundred thousand hungry citizens, and every shopfront in it is to let. Strike a better
                    lease than your colleagues.
                </p>
                <a
                    href="/auth/google/redirect"
                    className="mt-6 block rounded-full bg-[#E0456B] px-5 py-3 font-medium text-[#FFF6E9] hover:bg-[#c93a5e]"
                >
                    Continue with Google
                </a>
                {dev_sign_in && (
                    <button
                        type="button"
                        className="mt-3 block w-full cursor-pointer rounded-full border border-[#3A2A25]/20 px-5 py-3 text-sm font-medium hover:bg-[#3A2A25]/5"
                        onClick={() => router.post('/dev/session')}
                    >
                        Sign in as the developer
                    </button>
                )}
            </div>
        </main>
    );
}

Login.layout = (page: ReactNode) => <CityLayout>{page}</CityLayout>;
