import { Link, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { VaultMark } from '../landing/FigCraftArt';
import type { EventSummaryRecord } from '../../layouts/EventLayout';
import type { SharedProps } from '../../types';

interface FigCraftEventShellProps {
    event: EventSummaryRecord;
    activeNav:
        | 'ringkasan'
        | 'peserta'
        | 'wizard'
        | 'tampilan'
        | 'kategori'
        | 'form'
        | 'konten'
        | 'pengaturan';
    pendingVerificationCount?: number;
    portalBase: string;
    portalScheme?: string;
    children: ReactNode;
}

function eventStatusMeta(status: string, phase: string): { label: string; dot: string } {
    if (status === 'diblokir' || phase === 'diblokir') return { label: 'Diblokir', dot: '#FCA5A5' };
    if (status === 'selesai' || phase === 'arsip') return { label: 'Arsip', dot: '#AFB0B2' };
    if (phase === 'tenggang') return { label: 'Masa tenggang', dot: '#FBE180' };
    if (status === 'terbit' || phase === 'buka') return { label: 'Terbit', dot: '#A6E8CD' };
    return { label: 'Draf', dot: '#DAC6F9' };
}

export default function FigCraftEventShell({
    event,
    activeNav,
    pendingVerificationCount = 0,
    portalBase,
    portalScheme,
    children,
}: FigCraftEventShellProps) {
    const page = usePage<SharedProps>();
    const activeOrg = page.props.org?.active ?? null;
    const statusFlash = page.props.status ?? null;
    const errorFlash = page.props.error ?? null;
    const canManage = activeOrg?.role === 'pemilik' || activeOrg?.role === 'admin_event';

    const [drawerOpen, setDrawerOpen] = useState(false);
    const triggerRef = useRef<HTMLButtonElement | null>(null);
    const closeRef = useRef<HTMLButtonElement | null>(null);

    useEffect(() => {
        if (!drawerOpen) return;
        closeRef.current?.focus();
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape') {
                setDrawerOpen(false);
                triggerRef.current?.focus();
            }
        };
        document.addEventListener('keydown', onKey);
        return () => document.removeEventListener('keydown', onKey);
    }, [drawerOpen]);

    const statusMeta = eventStatusMeta(event.status, event.phase);
    const scheme = portalScheme === 'http' ? 'http' : 'https';
    const portalUrl = `${scheme}://${event.subdomain}.${portalBase}`;
    const isLive = event.status === 'terbit' || event.status === 'selesai';

    const operasionalItems = [
        { key: 'ringkasan', label: 'Ringkasan', href: `/dashboard/event/${event.id}`, badge: 0 },
        {
            key: 'peserta',
            label: 'Peserta',
            href: `/dashboard/event/${event.id}/peserta`,
            badge: pendingVerificationCount,
        },
    ];

    const portalItems = canManage
        ? [
              ...(event.status === 'draf'
                  ? [{ key: 'wizard', label: 'Wizard Terbit', href: `/dashboard/event/${event.id}/buat/1` }]
                  : []),
              { key: 'tampilan', label: 'Tampilan Portal', href: `/dashboard/event/${event.id}/tampilan` },
              { key: 'kategori', label: 'Kategori & Kuota', href: `/dashboard/event/${event.id}/kategori` },
              { key: 'form', label: 'Formulir', href: `/dashboard/event/${event.id}/form` },
              { key: 'konten', label: 'Dokumen & Info', href: `/dashboard/event/${event.id}/konten` },
              { key: 'pengaturan', label: 'Pengaturan Event', href: `/dashboard/event/${event.id}/pengaturan` },
          ]
        : [];

    const sidebarContent = (onNavigate?: () => void) => (
        <div className="flex h-full flex-col">
            <Link
                href="/dashboard"
                onClick={onNavigate}
                className="mb-5 flex min-h-[44px] items-center gap-2.5 text-[#FEFFFF] focus-visible:outline-[#DAC6F9]"
            >
                <VaultMark className="h-6 w-6 shrink-0" />
                <span className="text-[16px] font-semibold tracking-[-0.02em]">Ranavault</span>
            </Link>

            <div className="mb-6 rounded-[12px] border border-[#1E2024] bg-[#131417] p-3.5">
                <Link
                    href="/dashboard"
                    onClick={onNavigate}
                    className="inline-flex min-h-[32px] items-center text-[12px] font-medium text-[#AFB0B2] hover:text-[#FEFFFF] focus-visible:outline-[#DAC6F9]"
                >
                    &larr; Semua Event
                </Link>
                <p
                    className="mt-1 truncate text-[20px] leading-snug text-[#FEFFFF]"
                    style={{ fontFamily: 'var(--font-display)' }}
                >
                    {event.judul}
                </p>
                <div className="mt-1.5 flex items-center gap-2 text-[12px] text-[#AFB0B2]">
                    <span
                        className="h-2 w-2 shrink-0 rounded-full"
                        style={{ backgroundColor: statusMeta.dot }}
                        aria-hidden="true"
                    />
                    <span>{statusMeta.label}</span>
                </div>
                {isLive ? (
                    <a
                        href={portalUrl}
                        target="_blank"
                        rel="noreferrer"
                        className="mt-2.5 inline-flex min-h-[36px] w-full items-center justify-center rounded-[8px] border border-[#262830] bg-[#090A0C] px-3 text-[12px] font-medium text-[#FEFFFF] hover:border-[#3E414C] focus-visible:outline-[#DAC6F9]"
                    >
                        Buka Portal
                    </a>
                ) : null}
            </div>

            <nav aria-label="Navigasi event" className="flex-1 space-y-6">
                <div>
                    <p className="mb-2 px-3 text-[11px] font-medium tracking-[0.08em] text-[#AAABAD] uppercase">
                        Operasional
                    </p>
                    <ul className="space-y-1">
                        {operasionalItems.map((item) => {
                            const active = item.key === activeNav;
                            return (
                                <li key={item.key}>
                                    <Link
                                        href={item.href}
                                        onClick={onNavigate}
                                        aria-current={active ? 'page' : undefined}
                                        className={`flex min-h-[44px] items-center justify-between rounded-[10px] px-3 text-[14px] font-medium transition-colors focus-visible:outline-[#DAC6F9] ${
                                            active
                                                ? 'bg-[#1A1B1D] text-[#FEFFFF]'
                                                : 'text-[#AAABAD] hover:bg-[#131417] hover:text-[#FEFFFF]'
                                        }`}
                                    >
                                        <span>{item.label}</span>
                                        {item.badge > 0 ? (
                                            <span className="inline-flex min-w-[24px] items-center justify-center rounded-full bg-[#FBE180] px-2 py-0.5 text-[12px] font-semibold text-[#0C0C0F]">
                                                {item.badge}
                                            </span>
                                        ) : null}
                                    </Link>
                                </li>
                            );
                        })}
                    </ul>
                </div>

                {portalItems.length > 0 ? (
                    <div className="border-t border-[#1E2024] pt-5">
                        <p className="mb-2 px-3 text-[11px] font-medium tracking-[0.08em] text-[#AAABAD] uppercase">
                            Portal Event
                        </p>
                        <ul className="space-y-1">
                            {portalItems.map((item) => {
                                const active = item.key === activeNav;
                                return (
                                    <li key={item.key}>
                                        <Link
                                            href={item.href}
                                            onClick={onNavigate}
                                            aria-current={active ? 'page' : undefined}
                                            className={`flex min-h-[44px] items-center rounded-[10px] px-3 text-[14px] font-medium transition-colors focus-visible:outline-[#DAC6F9] ${
                                                active
                                                    ? 'bg-[#1A1B1D] text-[#FEFFFF]'
                                                    : 'text-[#AAABAD] hover:bg-[#131417] hover:text-[#FEFFFF]'
                                            }`}
                                        >
                                            {item.label}
                                        </Link>
                                    </li>
                                );
                            })}
                        </ul>
                    </div>
                ) : null}
            </nav>
        </div>
    );

    return (
        <div className="min-h-dvh overflow-x-hidden bg-[#090A0C] text-[#FEFFFF]">
            {/* Mobile compact header */}
            <header className="sticky top-0 z-30 flex items-center justify-between gap-3 border-b border-[#1E2024] bg-[#090A0C] px-4 py-2 lg:hidden">
                <Link href="/dashboard" className="flex min-h-[44px] min-w-0 items-center gap-2">
                    <VaultMark className="h-6 w-6 shrink-0" />
                    <span className="truncate text-[15px] font-semibold text-[#FEFFFF]">
                        {event.judul}
                    </span>
                </Link>
                <button
                    ref={triggerRef}
                    type="button"
                    onClick={() => setDrawerOpen(true)}
                    aria-expanded={drawerOpen}
                    aria-controls="event-mobile-drawer"
                    className="inline-flex min-h-[44px] shrink-0 items-center rounded-[8px] border border-[#262830] bg-[#131417] px-3.5 text-[14px] font-medium text-[#FEFFFF] focus-visible:outline-[#DAC6F9]"
                >
                    Menu
                </button>
            </header>

            {drawerOpen ? (
                <div className="fixed inset-0 z-50 flex lg:hidden">
                    <div
                        className="fixed inset-0 bg-black/70"
                        aria-hidden="true"
                        onClick={() => {
                            setDrawerOpen(false);
                            triggerRef.current?.focus();
                        }}
                    />
                    <aside
                        id="event-mobile-drawer"
                        role="dialog"
                        aria-modal="true"
                        aria-label="Menu navigasi event"
                        className="relative z-10 flex w-[280px] max-w-[85vw] flex-col border-r border-[#1E2024] bg-[#0E0F12] p-4 overflow-y-auto"
                    >
                        <div className="mb-3 flex justify-end">
                            <button
                                ref={closeRef}
                                type="button"
                                onClick={() => {
                                    setDrawerOpen(false);
                                    triggerRef.current?.focus();
                                }}
                                className="inline-flex min-h-[44px] items-center rounded-[8px] border border-[#262830] bg-[#131417] px-3.5 text-[14px] font-medium text-[#FEFFFF] focus-visible:outline-[#DAC6F9]"
                            >
                                Tutup
                            </button>
                        </div>
                        {sidebarContent(() => setDrawerOpen(false))}
                    </aside>
                </div>
            ) : null}

            <div className="flex min-h-dvh">
                <aside className="hidden w-[256px] shrink-0 border-r border-[#1E2024] bg-[#0E0F12] p-5 lg:block">
                    <div className="sticky top-5">{sidebarContent()}</div>
                </aside>

                <main className="min-w-0 flex-1 px-4 py-6 sm:px-6 lg:px-10 lg:py-9">
                    <div className="mx-auto max-w-[1120px]">
                        {statusFlash ? (
                            <div
                                role="status"
                                className="mb-6 rounded-[10px] border border-[#A6E8CD]/50 bg-[#A6E8CD]/10 px-4 py-3 text-[14px] text-[#A6E8CD]"
                            >
                                {statusFlash}
                            </div>
                        ) : null}
                        {errorFlash ? (
                            <div
                                role="alert"
                                className="mb-6 rounded-[10px] border border-[#FCA5A5]/50 bg-[#2A1215] px-4 py-3 text-[14px] text-[#FCA5A5]"
                            >
                                {errorFlash}
                            </div>
                        ) : null}
                        {children}
                    </div>
                </main>
            </div>
        </div>
    );
}
