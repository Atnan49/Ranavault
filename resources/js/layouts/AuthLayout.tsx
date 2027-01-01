import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';
import { VaultMark } from '../components/landing/FigCraftArt';

interface AuthLayoutProps {
    title: string;
    subtitle?: string;
    badge?: string;
    children: ReactNode;
}

export function BrandMark() {
    return (
        <span className="inline-flex items-center gap-2.5 text-[17px] font-semibold tracking-[-0.02em] text-[var(--ink)]">
            <svg
                width="26"
                height="26"
                viewBox="0 0 26 26"
                fill="none"
                aria-hidden="true"
                className="shrink-0"
            >
                <rect x="1" y="1" width="24" height="24" rx="6" fill="#15171A" />
                <rect x="7" y="7" width="12" height="12" rx="3" stroke="#FFFFFF" strokeWidth="2" />
                <rect x="11" y="11" width="4" height="4" rx="1" fill="#2F5BD8" />
            </svg>
            <span>Ranavault</span>
        </span>
    );
}

export default function AuthLayout({ title, subtitle, badge, children }: AuthLayoutProps) {
    return (
        <div className="flex min-h-dvh flex-col bg-[var(--lp-bg)] text-[var(--lp-ink)]">
            <header className="border-b border-[var(--lp-border)] px-5 sm:px-6">
                <div className="mx-auto flex h-[76px] max-w-[1120px] items-center justify-between">
                    <Link
                        href="/"
                        className="inline-flex min-h-[44px] items-center gap-2.5 text-[18px] font-semibold tracking-[-0.02em] text-[var(--lp-ink)]"
                    >
                        <VaultMark />
                        <span>Ranavault</span>
                    </Link>
                </div>
            </header>

            <main className="flex flex-1 items-center justify-center px-5 py-12 sm:px-6 sm:py-16">
                <div className="w-full max-w-[480px] rounded-[16px] border border-[var(--lp-border-soft)] bg-[var(--lp-surface)] p-6 sm:p-9">
                    {badge ? (
                        <span className="mb-4 inline-flex items-center rounded-full bg-[var(--lp-lavender)] px-3 py-1 text-[12px] font-medium leading-none text-[var(--lp-ink-pastel)]">
                            {badge}
                        </span>
                    ) : null}
                    <h1 className="font-[family-name:var(--font-display)] text-[34px] font-normal leading-[1.08] tracking-[-0.015em] text-[var(--lp-ink)] sm:text-[38px]">
                        {title}
                    </h1>
                    {subtitle ? (
                        <p className="mt-2.5 text-[14px] leading-[1.6] text-[var(--lp-muted)]">
                            {subtitle}
                        </p>
                    ) : null}
                    <div className="mt-6">{children}</div>
                </div>
            </main>
        </div>
    );
}
