import { Link, usePage } from '@inertiajs/react';
import { type MouseEvent, useEffect, useRef, useState } from 'react';
import type { SharedProps } from '../../types';
import { VaultMark } from './FigCraftArt';

interface LandingNavProps {
    activePath?: '/' | '/syarat' | '/privasi' | '/pengembalian';
}

const SECTION_IDS = ['dua-sisi', 'cara-kerja', 'harga', 'tanya-jawab'] as const;

const NAV_LINKS = [
    { id: 'beranda', href: '/', label: 'Beranda' },
    { id: 'dua-sisi', href: '/#dua-sisi', label: 'Fitur' },
    { id: 'cara-kerja', href: '/#cara-kerja', label: 'Cara Kerja' },
    { id: 'harga', href: '/#harga', label: 'Harga' },
    { id: 'tanya-jawab', href: '/#tanya-jawab', label: 'Tanya Jawab' },
];

function computeActiveSectionFromScroll(): string {
    let active = 'beranda';
    for (const id of SECTION_IDS) {
        const el = document.getElementById(id);
        if (el && el.getBoundingClientRect().top <= 180) {
            active = id;
        }
    }
    return active;
}

export default function LandingNav({ activePath = '/' }: LandingNavProps) {
    const { props } = usePage<SharedProps>();
    const user = props.auth?.user ?? null;
    const primaryHref = user ? '/dashboard' : '/masuk?tab=daftar';
    const primaryLabel = user ? 'Dashboard' : 'Buat Event';
    const loginHref = user ? '/dashboard' : '/masuk';
    const loginLabel = user ? 'Dashboard' : 'Masuk';

    const [menuOpen, setMenuOpen] = useState(false);
    const [activeSection, setActiveSection] = useState<string | null>(() =>
        activePath === '/' ? 'beranda' : null,
    );
    const triggerRef = useRef<HTMLButtonElement | null>(null);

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

    useEffect(() => {
        if (activePath !== '/') {
            setActiveSection(null);
            return;
        }

        const hashId = window.location.hash.replace(/^#/, '');
        if ((SECTION_IDS as readonly string[]).includes(hashId)) {
            setActiveSection(hashId);
        } else {
            setActiveSection(computeActiveSectionFromScroll());
        }

        let rafId = 0;
        const update = () => {
            rafId = 0;
            setActiveSection(computeActiveSectionFromScroll());
        };
        const scheduleUpdate = () => {
            if (rafId === 0) {
                rafId = window.requestAnimationFrame(update);
            }
        };
        const onHashChange = () => {
            const nextHash = window.location.hash.replace(/^#/, '');
            if ((SECTION_IDS as readonly string[]).includes(nextHash)) {
                setActiveSection(nextHash);
            } else {
                scheduleUpdate();
            }
        };

        window.addEventListener('scroll', scheduleUpdate, { passive: true });
        window.addEventListener('resize', scheduleUpdate, { passive: true });
        window.addEventListener('hashchange', onHashChange);

        return () => {
            if (rafId !== 0) window.cancelAnimationFrame(rafId);
            window.removeEventListener('scroll', scheduleUpdate);
            window.removeEventListener('resize', scheduleUpdate);
            window.removeEventListener('hashchange', onHashChange);
        };
    }, [activePath]);

    const handleHomeClick = (event: MouseEvent<Element>) => {
        setMenuOpen(false);
        if (activePath !== '/') return;
        event.preventDefault();
        setActiveSection('beranda');
        const prefersReduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        window.scrollTo({ top: 0, behavior: prefersReduced ? 'auto' : 'smooth' });
        if (window.location.hash) {
            window.history.replaceState(null, '', '/');
        }
    };

    const handleSectionClick = (id: string) => {
        setMenuOpen(false);
        if (activePath === '/') {
            setActiveSection(id);
        }
    };

    return (
        <header className="sticky top-0 z-40 border-b border-[var(--lp-border)] bg-[var(--lp-bg)]/95 backdrop-blur-xs">
            <div className="mx-auto flex h-[76px] max-w-[1120px] items-center justify-between gap-4 px-5 sm:px-6">
                <Link
                    href="/"
                    onClick={handleHomeClick}
                    className="inline-flex min-h-[44px] shrink-0 items-center gap-2.5 text-[18px] font-semibold tracking-[-0.02em] text-[var(--lp-ink)]"
                >
                    <VaultMark />
                    <span>Ranavault</span>
                </Link>

                <nav aria-label="Navigasi utama" className="hidden items-center gap-1 md:flex">
                    {NAV_LINKS.map((item) => {
                        const isActive = activeSection === item.id;
                        const className = isActive
                            ? 'inline-flex min-h-[44px] items-center rounded-full bg-[var(--lp-nav-active)] px-4 text-[14px] font-medium text-[var(--lp-ink)] transition-colors duration-[180ms]'
                            : 'inline-flex min-h-[44px] items-center rounded-full px-3.5 text-[14px] font-medium text-[var(--lp-nav-muted)] transition-colors duration-[180ms] hover:bg-[var(--lp-surface)] hover:text-[var(--lp-ink)]';

                        return item.href === '/' ? (
                            <Link
                                key={item.href}
                                href={item.href}
                                onClick={handleHomeClick}
                                className={className}
                                aria-current={isActive ? 'page' : undefined}
                            >
                                {item.label}
                            </Link>
                        ) : (
                            <a
                                key={item.href}
                                href={item.href}
                                onClick={() => handleSectionClick(item.id)}
                                className={className}
                                aria-current={isActive ? 'location' : undefined}
                            >
                                {item.label}
                            </a>
                        );
                    })}
                </nav>

                <div className="hidden items-center gap-3 md:flex">
                    {!user ? (
                        <Link
                            href={loginHref}
                            className="inline-flex min-h-[44px] items-center px-3 text-[14px] font-medium text-[var(--lp-nav-muted)] transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                        >
                            {loginLabel}
                        </Link>
                    ) : null}
                    <Link
                        href={primaryHref}
                        className="inline-flex min-h-[44px] shrink-0 items-center justify-center rounded-full bg-[var(--lp-cta-light-bg)] px-5 text-[14px] font-medium text-[var(--lp-cta-light-fg)] transition-[opacity,transform] duration-[180ms] ease-[var(--ease-smooth)] hover:opacity-90 active:scale-[0.98]"
                    >
                        {primaryLabel}
                    </Link>
                </div>

                <div className="flex items-center gap-2 md:hidden">
                    <Link
                        href={primaryHref}
                        className="inline-flex min-h-[44px] shrink-0 items-center justify-center rounded-full bg-[var(--lp-cta-light-bg)] px-4 text-[14px] font-medium text-[var(--lp-cta-light-fg)] transition-[opacity,transform] duration-[180ms] hover:opacity-90 active:scale-[0.98]"
                    >
                        {primaryLabel}
                    </Link>
                    <button
                        ref={triggerRef}
                        type="button"
                        onClick={() => setMenuOpen((prev) => !prev)}
                        aria-expanded={menuOpen}
                        aria-controls="lp-mobile-menu"
                        className="inline-flex min-h-[44px] items-center justify-center rounded-full border border-[var(--lp-border-soft)] bg-[var(--lp-surface)] px-4 text-[14px] font-medium text-[var(--lp-ink)] transition-colors duration-[180ms] hover:bg-[var(--lp-nav-active)]"
                    >
                        {menuOpen ? 'Tutup' : 'Menu'}
                    </button>
                </div>
            </div>

            {menuOpen ? (
                <div
                    id="lp-mobile-menu"
                    className="border-t border-[var(--lp-border)] bg-[var(--lp-bg)] px-5 py-4 md:hidden"
                >
                    <nav aria-label="Navigasi seluler" className="flex flex-col gap-1">
                        {NAV_LINKS.map((item) => {
                            const isActive = activeSection === item.id;
                            const mobileClass = isActive
                                ? 'flex min-h-[44px] items-center rounded-lg bg-[var(--lp-nav-active)] px-3 text-[15px] font-medium text-[var(--lp-ink)]'
                                : 'flex min-h-[44px] items-center rounded-lg px-3 text-[15px] font-medium text-[var(--lp-muted)] hover:bg-[var(--lp-surface)] hover:text-[var(--lp-ink)]';

                            return item.href === '/' ? (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    onClick={handleHomeClick}
                                    aria-current={isActive ? 'page' : undefined}
                                    className={mobileClass}
                                >
                                    {item.label}
                                </Link>
                            ) : (
                                <a
                                    key={item.href}
                                    href={item.href}
                                    onClick={() => handleSectionClick(item.id)}
                                    aria-current={isActive ? 'location' : undefined}
                                    className={mobileClass}
                                >
                                    {item.label}
                                </a>
                            );
                        })}
                        <Link
                            href={loginHref}
                            onClick={() => setMenuOpen(false)}
                            className="mt-2 flex min-h-[44px] items-center rounded-lg border-t border-[var(--lp-border)] px-3 pt-2 text-[15px] font-medium text-[var(--lp-ink)] hover:bg-[var(--lp-surface)]"
                        >
                            {loginLabel}
                        </Link>
                    </nav>
                </div>
            ) : null}
        </header>
    );
}
