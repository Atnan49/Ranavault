import { Link, usePage } from '@inertiajs/react';
import type { SharedProps } from '../../types';

export default function LandingFooter() {
    const { props } = usePage<SharedProps>();
    const user = props.auth?.user ?? null;

    return (
        <footer className="border-t border-[var(--lp-border)] bg-[var(--lp-bg)] py-8">
            <div className="mx-auto max-w-[1120px] px-5 sm:px-6">
                <div className="flex flex-col items-start justify-between gap-4 md:flex-row md:items-center">
                    <p className="text-[14px] text-[var(--lp-nav-muted)]">
                        <span className="font-semibold text-[var(--lp-ink)]">Ranavault</span> ·
                        Portal pendaftaran dan dashboard event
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
                            Syarat Layanan
                        </Link>
                        <Link
                            href="/privasi"
                            className="inline-flex min-h-[44px] items-center transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                        >
                            Kebijakan Privasi
                        </Link>
                        <Link
                            href="/pengembalian"
                            className="inline-flex min-h-[44px] items-center transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                        >
                            Pengembalian Dana
                        </Link>
                    </nav>
                </div>

                <div className="mt-5 flex flex-col items-start justify-between gap-2 border-t border-[var(--lp-border)] pt-4 text-[13px] text-[var(--lp-nav-muted)] md:flex-row md:items-center">
                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                        <a
                            href="mailto:support@ranavault.com"
                            className="inline-flex min-h-[44px] items-center transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                        >
                            support@ranavault.com
                        </a>
                        <span aria-hidden="true">·</span>
                        <a
                            href="tel:+6282323987559"
                            className="inline-flex min-h-[44px] items-center transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                        >
                            +62 823-2398-7559
                        </a>
                        <span aria-hidden="true">·</span>
                        <span>Ngawi, Jawa Timur</span>
                    </div>
                    <p>Senin sampai Jumat, 09.00 hingga 17.00 WIB</p>
                </div>
            </div>
        </footer>
    );
}
