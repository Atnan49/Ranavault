import { Link, router, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { VaultMark } from '../components/landing/FigCraftArt';
import type { SharedProps } from '../types';

interface DashboardLayoutProps {
    title: string;
    description?: string;
    headerRight?: ReactNode;
    children: ReactNode;
}

export default function DashboardLayout({
    title,
    description,
    headerRight,
    children,
}: DashboardLayoutProps) {
    const page = usePage<SharedProps>();
    const user = page.props.auth?.user ?? null;
    const activeOrg = page.props.org?.active ?? null;
    const orgList = page.props.org?.list ?? [];
    const status = page.props.status ?? null;
    const currentUrl = page.url.split('?')[0];

    const [menuOpen, setMenuOpen] = useState(false);
    const triggerRef = useRef<HTMLButtonElement | null>(null);
    const isOwner = activeOrg?.role === 'pemilik';
    const canManageEvents = activeOrg?.role === 'pemilik' || activeOrg?.role === 'admin_event';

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
        { href: '/dashboard', label: 'Semua Event', show: true },
        { href: '/dashboard/organisasi', label: 'Organisasi', show: isOwner },
        { href: '/dashboard/akun', label: 'Akun Saya', show: true },
    ].filter((item) => item.show);

    return (
        <div className="flex min-h-dvh flex-col bg-[#090A0C] text-[#FEFFFF]">
            <header className="sticky top-0 z-20 border-b border-[#1E2024] bg-[#090A0C]">
                <div className="mx-auto flex max-w-[1200px] items-center justify-between gap-4 px-5 py-3 sm:px-6">
                    <div className="flex min-w-0 items-center gap-3">
                        <Link
                            href="/dashboard"
                            className="inline-flex min-h-[44px] shrink-0 items-center gap-2.5 text-[17px] font-semibold tracking-[-0.02em] text-[#FEFFFF] focus-visible:outline-[#DAC6F9]"
                        >
                            <VaultMark className="h-6 w-6 shrink-0" />
                            <span>Ranavault</span>
                        </Link>

                        {activeOrg ? (
                            <>
                                <span
                                    aria-hidden="true"
                                    className="hidden text-[#3E414C] sm:inline"
                                >
                                    /
                                </span>
                                {orgList.length > 1 ? (
                                    <div className="hidden min-w-0 sm:block">
                                        <label className="sr-only" htmlFor="org-switcher-desktop">
                                            Organisasi aktif
                                        </label>
                                        <select
                                            id="org-switcher-desktop"
                                            value={activeOrg.id}
                                            onChange={(e) => handleSwitchOrg(Number(e.target.value))}
                                            className="min-h-[38px] max-w-[260px] rounded-full border border-[#262830] bg-[#131417] px-3.5 text-[13px] font-medium text-[#FEFFFF] focus-visible:outline-[#DAC6F9]"
                                        >
                                            {orgList.map((org) => (
                                                <option key={org.id} value={org.id}>
                                                    {org.nama}
                                                </option>
                                            ))}
                                        </select>
                                    </div>
                                ) : (
                                    <span className="hidden max-w-[280px] truncate rounded-full border border-[#262830] bg-[#131417] px-3.5 py-1.5 text-[13px] font-medium text-[#FEFFFF] sm:inline-flex">
                                        {activeOrg.nama} &middot; {activeOrg.role_label}
                                    </span>
                                )}
                            </>
                        ) : null}
                    </div>

                    <div className="hidden items-center gap-1.5 md:flex">
                        <nav aria-label="Navigasi panitia" className="flex items-center gap-1">
                            {navItems.map((item) => {
                                const active = currentUrl === item.href;
                                return (
                                    <Link
                                        key={item.href}
                                        href={item.href}
                                        aria-current={active ? 'page' : undefined}
                                        className={`inline-flex min-h-[40px] items-center rounded-full px-3.5 text-[13px] font-medium transition-colors focus-visible:outline-[#DAC6F9] ${
                                            active
                                                ? 'bg-[#1A1B1D] text-[#FEFFFF]'
                                                : 'text-[#AAABAD] hover:bg-[#131417] hover:text-[#FEFFFF]'
                                        }`}
                                    >
                                        {item.label}
                                    </Link>
                                );
                            })}
                        </nav>

                        <button
                            type="button"
                            onClick={handleLogout}
                            className="inline-flex min-h-[40px] shrink-0 items-center rounded-full px-3.5 text-[13px] font-medium text-[#AAABAD] transition-colors hover:bg-[#131417] hover:text-[#FEFFFF] focus-visible:outline-[#DAC6F9]"
                        >
                            Keluar
                        </button>

                        {canManageEvents ? (
                            <Link
                                href="/dashboard/buat"
                                className="rv-btn-primary ml-1 shrink-0 text-[13px]"
                            >
                                + Buat Event
                            </Link>
                        ) : null}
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
                        className="border-t border-[#1E2024] bg-[#0E0F12] px-5 py-4 md:hidden"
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
                                        className={`flex min-h-[44px] items-center rounded-[10px] px-3 text-[15px] font-medium ${
                                            active
                                                ? 'bg-[#1A1B1D] text-[#FEFFFF]'
                                                : 'text-[#AAABAD] hover:bg-[#131417] hover:text-[#FEFFFF]'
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
                                    className="mb-1.5 block text-[13px] font-medium text-[#AFB0B2]"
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
                                <p className="text-[12px] font-medium tracking-[0.06em] text-[#AAABAD] uppercase">
                                    Organisasi aktif
                                </p>
                                <p className="mt-1 truncate text-[14px] text-[#FEFFFF]">
                                    {activeOrg.nama} &middot; {activeOrg.role_label}
                                </p>
                            </div>
                        ) : null}

                        <div className="mt-4 flex flex-col gap-2 border-t border-[#1E2024] pt-4">
                            {canManageEvents ? (
                                <Link
                                    href="/dashboard/buat"
                                    onClick={() => setMenuOpen(false)}
                                    className="rv-btn-primary w-full"
                                >
                                    + Buat Event
                                </Link>
                            ) : null}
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

            <main className="mx-auto w-full max-w-[1200px] flex-1 px-5 py-9 sm:px-6 sm:py-12">
                {user && !user.verified ? (
                    <div
                        role="status"
                        className="rv-alert-warn mb-6 flex flex-col justify-between gap-3 px-4 py-3 text-[14px] sm:flex-row sm:items-center"
                    >
                        <span>
                            Email <strong>{user.email}</strong> belum terverifikasi. Verifikasi
                            diperlukan sebelum mengundang panitia baru.
                        </span>
                        <Link
                            href="/verifikasi-email"
                            className="rv-btn-secondary shrink-0 text-[13px]"
                        >
                            Verifikasi Email
                        </Link>
                    </div>
                ) : null}

                {status ? (
                    <div
                        role="status"
                        className="mb-6 rounded-[12px] border border-[#A6E8CD]/40 bg-[#A6E8CD]/10 px-4 py-3 text-[14px] text-[#A6E8CD]"
                    >
                        {status}
                    </div>
                ) : null}

                <div className="mb-8 flex flex-wrap items-end justify-between gap-4">
                    <div className="min-w-0">
                        <h1 className="font-[family-name:var(--font-display)] text-[38px] font-normal leading-[1.06] tracking-[-0.015em] text-[#FEFFFF] sm:text-[48px]">
                            {title}
                        </h1>
                        {description ? (
                            <p className="mt-2 max-w-[65ch] text-[15px] leading-relaxed text-[#AFB0B2]">
                                {description}
                            </p>
                        ) : null}
                    </div>
                    {headerRight ? <div className="flex flex-wrap items-center gap-2">{headerRight}</div> : null}
                </div>

                {children}
            </main>
        </div>
    );
}
