import { Link, usePage } from '@inertiajs/react';
import type { SharedProps } from '../../types';

export default function LandingFooter() {
    const { props } = usePage<SharedProps>();
    const user = props.auth?.user ?? null;

    return (
        <footer className="border-t border-[var(--lp-border)] bg-[var(--lp-bg)] py-10">
            <div className="mx-auto flex max-w-[1120px] flex-col items-start justify-between gap-8 px-5 md:flex-row md:items-start sm:px-6">
                <div className="max-w-[46ch] space-y-2 text-[14px] leading-[1.6] text-[var(--lp-nav-muted)]">
                    <p>
                        <span className="font-semibold text-[var(--lp-ink)]">Ranavault</span> ·
                        Portal pendaftaran dan dashboard event
                    </p>
                    <p>
                        Dusun Teluk, RT 02/RW 03, Desa Sambirejo, Kec. Mantingan, Kab. Ngawi, Jawa
                        Timur 63257
                    </p>
                    <div className="flex flex-wrap items-center gap-x-5 gap-y-1">
                        <a
                            href="mailto:support@ranavault.com"
                            className="inline-flex min-h-[44px] items-center text-[var(--lp-ink)] transition-colors duration-[180ms] hover:text-[var(--lp-lavender)]"
                        >
                            support@ranavault.com
                        </a>
                        <a
                            href="tel:+6287838748563"
                            className="inline-flex min-h-[44px] items-center text-[var(--lp-ink)] transition-colors duration-[180ms] hover:text-[var(--lp-lavender)]"
                        >
                            +62 878-3874-8563
                        </a>
                    </div>
                    <p className="text-[13px]">
                        Jam operasional: Senin sampai Jumat, 09.00 hingga 17.00 WIB
                    </p>
                </div>

                <nav
                    aria-label="Tautan footer"
                    className="flex flex-wrap items-center gap-x-5 gap-y-1 text-[14px] text-[var(--lp-nav-muted)] md:max-w-[420px] md:justify-end"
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
        </footer>
    );
}
