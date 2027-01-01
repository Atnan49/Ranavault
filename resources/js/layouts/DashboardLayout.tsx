import { Link, router, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { SharedProps } from '../types';
import { BrandMark } from './AuthLayout';

interface DashboardLayoutProps {
    title: string;
    description?: string;
    children: ReactNode;
}

export default function DashboardLayout({ title, description, children }: DashboardLayoutProps) {
    const page = usePage<SharedProps>();
    const user = page.props.auth?.user ?? null;
    const activeOrg = page.props.org?.active ?? null;
    const orgList = page.props.org?.list ?? [];
    const status = page.props.status ?? null;
    const currentUrl = page.url.split('?')[0];

    const [menuOpen, setMenuOpen] = useState(false);
    const triggerRef = useRef<HTMLButtonElement | null>(null);
    const isOwner = activeOrg?.role === 'pemilik';

    useEffect(() => {
        if (!menuOpen) return;
        const onKey = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                setMenuOpen(false);
                triggerRef.current?.focus();
            }
        };
        document.addEventListener('keydown', onKey);
        return () => document.removeEventListener('keydown', onKey);
    }, [menuOpen]);

    const handleSwitchOrg = (orgId: number) => {
        router.post(
            '/dashboard/organisasi-aktif',
            { organization_id: orgId },
            { preserveScroll: true },
        );
    };

    const handleLogout = () => {
        router.post('/keluar');
    };

    const navItems = [
        { href: '/dashboard', label: 'Semua event', show: true },
        { href: '/dashboard/organisasi', label: 'Organisasi', show: isOwner },
        { href: '/dashboard/akun', label: 'Akun saya', show: true },
    ].filter((item) => item.show);

    return (
        <div className="flex min-h-dvh flex-col bg-[var(--bg-subtle)] text-[var(--ink)]">
            <header className="sticky top-0 z-20 border-b border-[var(--line)] bg-[var(--bg)]">
                <div className="mx-auto flex max-w-5xl items-center justify-between gap-4 px-4 py-2 sm:px-6">
                    <div className="flex min-w-0 items-center gap-6">
                        <Link
                            href="/dashboard"
                            className="inline-flex min-h-[44px] shrink-0 items-center"
                        >
                            <BrandMark />
                        </Link>
                        <nav
                            aria-label="Navigasi panitia"
                            className="hidden items-center gap-1 md:flex"
                        >
                            {navItems.map((item) => {
                                const active = currentUrl === item.href;
                                return (
                                    <Link
                                        key={item.href}
                                        href={item.href}
                                        aria-current={active ? 'page' : undefined}
                                        className={`inline-flex min-h-[44px] items-center rounded-[var(--radius-control)] px-3 text-[14px] font-medium transition-colors ${
                                            active
                                                ? 'bg-[var(--bg-subtle)] text-[var(--ink)] underline decoration-[var(--accent)] decoration-2 underline-offset-8'
                                                : 'text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]'
                                        }`}
                                    >
                                        {item.label}
                                    </Link>
                                );
                            })}
                        </nav>
                    </div>

                    <div className="hidden items-center gap-3 md:flex">
                        {orgList.length > 1 && activeOrg ? (
                            <label className="sr-only" htmlFor="org-switcher-desktop">
                                Organisasi aktif
                            </label>
                        ) : null}
                        {orgList.length > 1 && activeOrg ? (
                            <select
                                id="org-switcher-desktop"
                                value={activeOrg.id}
                                onChange={(e) => handleSwitchOrg(Number(e.target.value))}
                                className="rv-input max-w-[200px] text-[14px]"
                            >
                                {orgList.map((org) => (
                                    <option key={org.id} value={org.id}>
                                        {org.nama}
                                    </option>
                                ))}
                            </select>
                        ) : activeOrg ? (
                            <span className="max-w-[200px] truncate text-[14px] text-[var(--ink-muted)]">
                                {activeOrg.nama}
                            </span>
                        ) : null}

                        <button
                            type="button"
                            onClick={handleLogout}
                            className="rv-btn-secondary shrink-0 text-[14px]"
                        >
                            Keluar
                        </button>
                    </div>

                    <button
                        ref={triggerRef}
                        type="button"
                        onClick={() => setMenuOpen((prev) => !prev)}
                        aria-expanded={menuOpen}
                        aria-controls="mobile-nav-panel"
                        className="rv-btn-secondary shrink-0 text-[14px] md:hidden"
                    >
                        Menu
                    </button>
                </div>

                {menuOpen ? (
                    <div
                        id="mobile-nav-panel"
                        className="border-t border-[var(--line)] bg-[var(--bg)] px-4 py-4 md:hidden"
                    >
                        <nav aria-label="Navigasi seluler" className="flex flex-col gap-1">
                            {navItems.map((item) => {
                                const active = currentUrl === item.href;
                                return (
                                    <Link
                                        key={item.href}
                                        href={item.href}
                                        onClick={() => setMenuOpen(false)}
                                        aria-current={active ? 'page' : undefined}
                                        className={`flex min-h-[44px] items-center rounded-[var(--radius-control)] px-3 text-[15px] font-medium ${
                                            active
                                                ? 'bg-[var(--bg-subtle)] text-[var(--ink)]'
                                                : 'text-[var(--ink-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--ink)]'
                                        }`}
                                    >
                                        {item.label}
                                    </Link>
                                );
                            })}
                        </nav>

                        {orgList.length > 1 && activeOrg ? (
                            <div className="mt-4">
                                <label
                                    htmlFor="org-switcher-mobile"
                                    className="mb-1.5 block text-[13px] font-medium text-[var(--ink-muted)]"
                                >
                                    Organisasi aktif
                                </label>
                                <select
                                    id="org-switcher-mobile"
                                    value={activeOrg.id}
                                    onChange={(e) => {
                                        handleSwitchOrg(Number(e.target.value));
                                        setMenuOpen(false);
                                    }}
                                    className="rv-input"
                                >
                                    {orgList.map((org) => (
                                        <option key={org.id} value={org.id}>
                                            {org.nama}
                                        </option>
                                    ))}
                                </select>
                            </div>
                        ) : activeOrg ? (
                            <div className="mt-4">
                                <p className="text-[13px] font-medium text-[var(--ink-muted)]">
                                    Organisasi aktif
                                </p>
                                <p className="mt-1 truncate text-[14px] text-[var(--ink)]">
                                    {activeOrg.nama}
                                </p>
                            </div>
                        ) : null}

                        <div className="mt-4 border-t border-[var(--line)] pt-4">
                            <button
                                type="button"
                                onClick={handleLogout}
                                className="rv-btn-secondary w-full"
                            >
                                Keluar
                            </button>
                        </div>
                    </div>
                ) : null}
            </header>

            <main className="mx-auto w-full max-w-5xl flex-1 px-4 py-8 sm:px-6 sm:py-10">
                {user && !user.verified ? (
                    <div
                        role="status"
                        className="mb-6 flex flex-col justify-between gap-3 rounded-[var(--radius-card)] border border-[#F5D08A] bg-[#FFFAEB] px-4 py-3 text-[14px] text-[#7A2E0E] sm:flex-row sm:items-center"
                    >
                        <span>
                            Email <strong>{user.email}</strong> belum terverifikasi. Verifikasi
                            diperlukan sebelum mengundang panitia baru.
                        </span>
                        <Link
                            href="/verifikasi-email"
                            className="rv-btn-secondary shrink-0 text-[14px]"
                        >
                            Verifikasi email
                        </Link>
                    </div>
                ) : null}

                {status ? (
                    <div
                        role="status"
                        className="mb-6 rounded-[var(--radius-card)] border border-[#ABEFC6] bg-[var(--success-bg)] px-4 py-3 text-[14px] text-[var(--success)]"
                    >
                        {status}
                    </div>
                ) : null}

                <div className="mb-8">
                    <h1 className="text-[28px] font-semibold leading-tight tracking-[-0.02em] text-[var(--ink)] sm:text-[32px]">
                        {title}
                    </h1>
                    {description ? (
                        <p className="mt-2 max-w-[65ch] text-[15px] leading-relaxed text-[var(--ink-muted)]">
                            {description}
                        </p>
                    ) : null}
                </div>

                {children}
            </main>
        </div>
    );
}
