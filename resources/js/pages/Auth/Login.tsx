import { useAct } from '../../support/act';

export default function Login({ dev_sign_in }: { dev_sign_in: boolean }) {
    const signingIn = useAct();

    return (
        <main className="absolute inset-0 flex items-center justify-center bg-night/35">
            <div className="w-[24rem] rounded-2xl bg-paper p-8 text-center text-ink shadow-panel">
                <p className="font-mono text-[11px] tracking-widest text-rose uppercase">Sweet Terms</p>
                <h2 className="mt-1 font-serif text-4xl italic">Welcome to Crumbtown</h2>
                <p className="mt-3 text-sm text-ink/75">
                    A city of a hundred thousand hungry citizens, and every shopfront in it is to let. Strike a better
                    lease than your colleagues.
                </p>
                <a
                    href="/auth/google/redirect"
                    className="mt-6 block rounded-full bg-rose px-5 py-3 font-medium text-paper hover:bg-rose-deep"
                >
                    Continue with Google
                </a>
                {dev_sign_in && (
                    <button
                        type="button"
                        className="mt-3 block w-full cursor-pointer rounded-full border border-ink/20 px-5 py-3 text-sm font-medium hover:bg-ink/5 disabled:cursor-default disabled:opacity-50"
                        disabled={signingIn.processing}
                        onClick={() => signingIn.act('post', '/dev/session')}
                    >
                        Sign in as the developer
                    </button>
                )}
            </div>
        </main>
    );
}
