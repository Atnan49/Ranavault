import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

interface AuthLayoutProps {
    title: string;
    subtitle?: string;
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

export default function AuthLayout({ title, subtitle, children }: AuthLayoutProps) {
    return (
        <div className="flex min-h-dvh flex-col bg-[var(--bg-subtle)] text-[var(--ink)]">
            <header className="px-6 py-6">
                <div className="mx-auto flex max-w-[440px] items-center justify-between">
                    <Link href="/masuk" className="inline-flex min-h-[44px] items-center">
                        <BrandMark />
                    </Link>
                </div>
            </header>

            <main className="flex flex-1 items-start justify-center px-4 pb-16 pt-4 sm:px-6 sm:pt-10">
                <div className="rv-card w-full max-w-[440px] p-6 sm:p-8">
                    <h1 className="text-[24px] font-semibold leading-tight tracking-[-0.02em] text-[var(--ink)]">
                        {title}
                    </h1>
                    {subtitle ? (
                        <p className="mt-2 text-[15px] leading-relaxed text-[var(--ink-muted)]">
                            {subtitle}
                        </p>
                    ) : null}
                    <div className="mt-6">{children}</div>
                </div>
            </main>
        </div>
    );
}
