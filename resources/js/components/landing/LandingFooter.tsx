import { Link, usePage } from '@inertiajs/react';
import type { SharedProps } from '../../types';

export default function LandingFooter() {
    const { props } = usePage<SharedProps>();
    const user = props.auth?.user ?? null;

    return (
        <footer className="border-t border-[var(--lp-border)] bg-[var(--lp-bg)] py-8">
            <div className="mx-auto flex max-w-[1120px] flex-col items-start justify-between gap-4 px-5 sm:flex-row sm:items-center sm:px-6">
                <p className="text-[14px] text-[var(--lp-nav-muted)]">
                    <span className="font-semibold text-[var(--lp-ink)]">Ranavault</span> · Portal
                    pendaftaran dan dashboard event
                </p>

                <nav
                    aria-label="Tautan footer"
                    className="flex flex-wrap items-center gap-x-5 gap-y-1 text-[14px] text-[var(--lp-nav-muted)]"
                >
                    <a
                        href="/#dua-sisi"
                        className="inline-flex min-h-[44px] items-center transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                    >
                        Fitur
                    </a>
                    <a
                        href="/#harga"
                        className="inline-flex min-h-[44px] items-center transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                    >
                        Harga
                    </a>
                    <a
                        href="/#tanya-jawab"
                        className="inline-flex min-h-[44px] items-center transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                    >
                        Tanya Jawab
                    </a>
                    <Link
                        href={user ? '/dashboard' : '/masuk'}
                        className="inline-flex min-h-[44px] items-center transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                    >
                        {user ? 'Dashboard' : 'Masuk'}
                    </Link>
                    <Link
                        href="/syarat"
                        className="inline-flex min-h-[44px] items-center transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                    >
                        Syarat
                    </Link>
                    <Link
                        href="/privasi"
                        className="inline-flex min-h-[44px] items-center transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                    >
                        Privasi
                    </Link>
                </nav>
            </div>
        </footer>
    );
}
