import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, type KeyboardEvent, useRef, useState } from 'react';
import { PillArrow, VaultMark } from '../../components/landing/FigCraftArt';
import type { SharedProps } from '../../types';

interface MasukProps {
    tab?: 'masuk' | 'daftar';
}

export default function Masuk({ tab = 'masuk' }: MasukProps) {
    const { props } = usePage<SharedProps>();
    const status = props.status ?? null;
    const error = props.error ?? null;
    const [mode, setMode] = useState<'masuk' | 'daftar'>(tab);
    const masukTabRef = useRef<HTMLButtonElement | null>(null);
    const daftarTabRef = useRef<HTMLButtonElement | null>(null);

    const onTabKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
        if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
            event.preventDefault();
            const next = mode === 'masuk' ? 'daftar' : 'masuk';
            setMode(next);
            if (next === 'masuk') {
                masukTabRef.current?.focus();
            } else {
                daftarTabRef.current?.focus();
            }
        }
    };

    const loginForm = useForm({
        email: '',
        password: '',
        remember: false,
    });

    const signupForm = useForm({
        name: '',
        email: '',
        password: '',
        password_confirmation: '',
    });

    const onLoginSubmit = (event: FormEvent) => {
        event.preventDefault();
        loginForm.post('/masuk');
    };

    const onSignupSubmit = (event: FormEvent) => {
        event.preventDefault();
        signupForm.post('/daftar');
    };

    return (
        <>
            <Head
                title={
                    mode === 'masuk' ? 'Masuk ke Ranavault' : 'Buat akun Ranavault'
                }
            />
            <div className="grid min-h-dvh grid-cols-1 bg-[var(--lp-bg)] text-[var(--lp-ink)] lg:grid-cols-[1.05fr_1fr]">
                {/* Mobile Header */}
                <header className="border-b border-[var(--lp-border)] px-5 lg:hidden">
                    <div className="flex h-[68px] items-center">
                        <Link
                            href="/"
                            className="inline-flex min-h-[44px] items-center gap-2.5 text-[18px] font-semibold tracking-[-0.02em] text-[var(--lp-ink)]"
                        >
                            <VaultMark />
                            <span>Ranavault</span>
                        </Link>
                    </div>
                </header>

                {/* Left Editorial Panel (Desktop) */}
                <aside className="hidden flex-col justify-between border-r border-[var(--lp-border)] px-12 py-10 lg:flex xl:px-16">
                    <Link
                        href="/"
                        className="inline-flex min-h-[44px] w-fit items-center gap-2.5 text-[18px] font-semibold tracking-[-0.02em] text-[var(--lp-ink)]"
                    >
                        <VaultMark />
                        <span>Ranavault</span>
                    </Link>

                    <div className="max-w-[540px]">
                        <div className="flex flex-wrap items-center gap-2">
                            <span className="inline-flex items-center rounded-full bg-[var(--lp-lavender)] px-3 py-1 text-[12px] font-medium leading-none text-[var(--lp-ink-pastel)]">
                                Lomba
                            </span>
                            <span className="inline-flex items-center rounded-full bg-[var(--lp-mint)] px-3 py-1 text-[12px] font-medium leading-none text-[var(--lp-ink-pastel)]">
                                Seminar
                            </span>
                            <span className="inline-flex items-center rounded-full bg-[var(--lp-yellow)] px-3 py-1 text-[12px] font-medium leading-none text-[var(--lp-ink-pastel)]">
                                Komunitas
                            </span>
                        </div>

                        <h2 className="mt-6 font-[family-name:var(--font-display)] text-[clamp(42px,4.2vw,56px)] font-normal leading-[1.06] tracking-[-0.02em] text-[var(--lp-ink)]">
                            Satu ruang untuk semua event organisasimu.
                        </h2>
                        <p className="mt-4 max-w-[44ch] text-[16px] leading-[1.6] text-[var(--lp-muted)]">
                            Portal pendaftaran dengan alamat dan identitas acaramu sendiri. Data
                            event tersimpan di bawah organisasi, bukan akun pribadi.
                        </p>
                    </div>

                    <p className="text-[13px] text-[var(--lp-nav-muted)]">
                        ranavault.com · Khusus panitia &amp; pengelola event
                    </p>
                </aside>

                {/* Right Form Panel */}
                <main className="flex items-center justify-center px-5 py-10 sm:px-8 lg:py-12">
                    <div className="w-full max-w-[440px] rounded-[16px] border border-[var(--lp-border-soft)] bg-[var(--lp-surface)] p-6 sm:p-9">
                        <h1 className="font-[family-name:var(--font-display)] text-[34px] font-normal leading-[1.08] tracking-[-0.015em] text-[var(--lp-ink)]">
                            {mode === 'masuk' ? 'Masuk ke Ranavault' : 'Buat akun Ranavault'}
                        </h1>
                        <p className="mt-2 text-[14px] leading-[1.55] text-[var(--lp-muted)]">
                            {mode === 'masuk'
                                ? 'Gunakan akun Google atau email panitia untuk mengelola event.'
                                : 'Organisasi pribadi langsung dibuat otomatis setelah Anda mendaftar.'}
                        </p>

                        {status ? (
                            <div
                                role="status"
                                className="mt-5 rounded-[10px] border border-[#245242] bg-[#10241C] px-3.5 py-2.5 text-[14px] text-[var(--lp-mint)]"
                            >
                                {status}
                            </div>
                        ) : null}

                        {error ? (
                            <div
                                role="alert"
                                className="mt-5 rounded-[10px] border border-[#5A2429] bg-[#2A1215] px-3.5 py-2.5 text-[14px] text-[#FCA5A5]"
                            >
                                {error}
                            </div>
                        ) : null}

                        <div
                            role="tablist"
                            aria-label="Pilih mode autentikasi"
                            className="mt-6 grid grid-cols-2 gap-1 rounded-[10px] border border-[var(--lp-border)] bg-[var(--lp-bg)] p-1"
                        >
                            <button
                                ref={masukTabRef}
                                id="tab-masuk"
                                type="button"
                                role="tab"
                                aria-selected={mode === 'masuk'}
                                aria-controls="panel-masuk"
                                tabIndex={mode === 'masuk' ? 0 : -1}
                                onClick={() => setMode('masuk')}
                                onKeyDown={onTabKeyDown}
                                className={`min-h-[44px] rounded-[8px] text-[14px] font-medium transition-colors duration-[180ms] ${
                                    mode === 'masuk'
                                        ? 'bg-[var(--lp-nav-active)] text-[var(--lp-ink)]'
                                        : 'text-[var(--lp-nav-muted)] hover:text-[var(--lp-ink)]'
                                }`}
                            >
                                Masuk
                            </button>
                            <button
                                ref={daftarTabRef}
                                id="tab-daftar"
                                type="button"
                                role="tab"
                                aria-selected={mode === 'daftar'}
                                aria-controls="panel-daftar"
                                tabIndex={mode === 'daftar' ? 0 : -1}
                                onClick={() => setMode('daftar')}
                                onKeyDown={onTabKeyDown}
                                className={`min-h-[44px] rounded-[8px] text-[14px] font-medium transition-colors duration-[180ms] ${
                                    mode === 'daftar'
                                        ? 'bg-[var(--lp-nav-active)] text-[var(--lp-ink)]'
                                        : 'text-[var(--lp-nav-muted)] hover:text-[var(--lp-ink)]'
                                }`}
                            >
                                Daftar
                            </button>
                        </div>

                        <a
                            href="/auth/google/redirect"
                            className="lp-btn-pill mt-5 w-full gap-2.5"
                        >
                            <span className="font-semibold" aria-hidden="true">
                                G
                            </span>
                            <span>Lanjutkan dengan Google</span>
                        </a>

                        <div className="my-5 flex items-center gap-3 text-[13px] text-[var(--lp-nav-muted)]">
                            <span
                                className="h-px flex-1 bg-[var(--lp-border-soft)]"
                                aria-hidden="true"
                            />
                            <span>
                                {mode === 'masuk'
                                    ? 'atau masuk dengan email'
                                    : 'atau daftar dengan email'}
                            </span>
                            <span
                                className="h-px flex-1 bg-[var(--lp-border-soft)]"
                                aria-hidden="true"
                            />
                        </div>

                        <div
                            id={mode === 'masuk' ? 'panel-masuk' : 'panel-daftar'}
                            role="tabpanel"
                            aria-labelledby={mode === 'masuk' ? 'tab-masuk' : 'tab-daftar'}
                        >
                            {mode === 'masuk' ? (
                                <form onSubmit={onLoginSubmit} className="space-y-4">
                                    <div>
                                        <label
                                            htmlFor="login-email"
                                            className="mb-1.5 block text-[13px] font-medium text-[var(--lp-muted)]"
                                        >
                                            Email panitia
                                        </label>
                                        <input
                                            id="login-email"
                                            type="email"
                                            autoComplete="email"
                                            required
                                            value={loginForm.data.email}
                                            onChange={(e) =>
                                                loginForm.setData('email', e.target.value)
                                            }
                                            className="lp-input"
                                            placeholder="panitia@organisasi.id"
                                        />
                                        {loginForm.errors.email ? (
                                            <p className="mt-1.5 text-[13px] text-[#FCA5A5]">
                                                {loginForm.errors.email}
                                            </p>
                                        ) : null}
                                    </div>

                                    <div>
                                        <div className="mb-1.5 flex items-center justify-between gap-2">
                                            <label
                                                htmlFor="login-password"
                                                className="text-[13px] font-medium text-[var(--lp-muted)]"
                                            >
                                                Kata sandi
                                            </label>
                                            <Link
                                                href="/lupa-sandi"
                                                className="inline-flex min-h-[44px] items-center text-[13px] font-medium text-[var(--lp-lavender)] hover:underline"
                                            >
                                                Lupa kata sandi?
                                            </Link>
                                        </div>
                                        <input
                                            id="login-password"
                                            type="password"
                                            autoComplete="current-password"
                                            required
                                            value={loginForm.data.password}
                                            onChange={(e) =>
                                                loginForm.setData('password', e.target.value)
                                            }
                                            className="lp-input"
                                            placeholder="Masukkan kata sandi..."
                                        />
                                        {loginForm.errors.password ? (
                                            <p className="mt-1.5 text-[13px] text-[#FCA5A5]">
                                                {loginForm.errors.password}
                                            </p>
                                        ) : null}
                                    </div>

                                    <label className="flex min-h-[44px] items-center gap-2.5 text-[14px] text-[var(--lp-muted)]">
                                        <input
                                            type="checkbox"
                                            checked={loginForm.data.remember}
                                            onChange={(e) =>
                                                loginForm.setData('remember', e.target.checked)
                                            }
                                            className="h-4 w-4 rounded border-[var(--lp-border-soft)] bg-[var(--lp-bg)] accent-[var(--lp-lavender)]"
                                        />
                                        <span>Tetap masuk di perangkat ini</span>
                                    </label>

                                    <button
                                        type="submit"
                                        disabled={loginForm.processing}
                                        className="lp-btn-pill w-full gap-3 py-1.5 pl-1.5 pr-6"
                                    >
                                        <span className="inline-flex h-9 w-9 items-center justify-center rounded-full bg-[var(--lp-cta-dark-bg)] text-[var(--lp-cta-dark-fg)]">
                                            <PillArrow />
                                        </span>
                                        <span>
                                            {loginForm.processing
                                                ? 'Memproses...'
                                                : 'Masuk ke Dashboard'}
                                        </span>
                                    </button>
                                </form>
                            ) : (
                                <form onSubmit={onSignupSubmit} className="space-y-4">
                                    <div>
                                        <label
                                            htmlFor="signup-name"
                                            className="mb-1.5 block text-[13px] font-medium text-[var(--lp-muted)]"
                                        >
                                            Nama lengkap
                                        </label>
                                        <input
                                            id="signup-name"
                                            type="text"
                                            autoComplete="name"
                                            required
                                            value={signupForm.data.name}
                                            onChange={(e) =>
                                                signupForm.setData('name', e.target.value)
                                            }
                                            className="lp-input"
                                            placeholder="Nama lengkap Anda"
                                        />
                                        {signupForm.errors.name ? (
                                            <p className="mt-1.5 text-[13px] text-[#FCA5A5]">
                                                {signupForm.errors.name}
                                            </p>
                                        ) : null}
                                    </div>

                                    <div>
                                        <label
                                            htmlFor="signup-email"
                                            className="mb-1.5 block text-[13px] font-medium text-[var(--lp-muted)]"
                                        >
                                            Email panitia
                                        </label>
                                        <input
                                            id="signup-email"
                                            type="email"
                                            autoComplete="email"
                                            required
                                            value={signupForm.data.email}
                                            onChange={(e) =>
                                                signupForm.setData('email', e.target.value)
                                            }
                                            className="lp-input"
                                            placeholder="panitia@organisasi.id"
                                        />
                                        {signupForm.errors.email ? (
                                            <p className="mt-1.5 text-[13px] text-[#FCA5A5]">
                                                {signupForm.errors.email}
                                            </p>
                                        ) : null}
                                    </div>

                                    <div>
                                        <label
                                            htmlFor="signup-password"
                                            className="mb-1.5 block text-[13px] font-medium text-[var(--lp-muted)]"
                                        >
                                            Kata sandi
                                        </label>
                                        <input
                                            id="signup-password"
                                            type="password"
                                            autoComplete="new-password"
                                            required
                                            minLength={8}
                                            value={signupForm.data.password}
                                            onChange={(e) =>
                                                signupForm.setData('password', e.target.value)
                                            }
                                            className="lp-input"
                                            placeholder="Minimal 8 karakter"
                                        />
                                        {signupForm.errors.password ? (
                                            <p className="mt-1.5 text-[13px] text-[#FCA5A5]">
                                                {signupForm.errors.password}
                                            </p>
                                        ) : null}
                                    </div>

                                    <div>
                                        <label
                                            htmlFor="signup-password-confirmation"
                                            className="mb-1.5 block text-[13px] font-medium text-[var(--lp-muted)]"
                                        >
                                            Ulangi kata sandi
                                        </label>
                                        <input
                                            id="signup-password-confirmation"
                                            type="password"
                                            autoComplete="new-password"
                                            required
                                            minLength={8}
                                            value={signupForm.data.password_confirmation}
                                            onChange={(e) =>
                                                signupForm.setData(
                                                    'password_confirmation',
                                                    e.target.value,
                                                )
                                            }
                                            className="lp-input"
                                            placeholder="Ulangi kata sandi..."
                                        />
                                    </div>

                                    <button
                                        type="submit"
                                        disabled={signupForm.processing}
                                        className="lp-btn-pill w-full gap-3 py-1.5 pl-1.5 pr-6"
                                    >
                                        <span className="inline-flex h-9 w-9 items-center justify-center rounded-full bg-[var(--lp-cta-dark-bg)] text-[var(--lp-cta-dark-fg)]">
                                            <PillArrow />
                                        </span>
                                        <span>
                                            {signupForm.processing
                                                ? 'Membuat akun...'
                                                : 'Buat Akun & Masuk'}
                                        </span>
                                    </button>
                                </form>
                            )}
                        </div>

                        <div className="mt-6 border-t border-[var(--lp-border-soft)] pt-5 text-[13px] text-[var(--lp-muted)]">
                            {mode === 'masuk' ? (
                                <p>
                                    Belum punya akun organisasi?{' '}
                                    <button
                                        type="button"
                                        onClick={() => setMode('daftar')}
                                        className="inline-flex min-h-[44px] items-center font-medium text-[var(--lp-lavender)] hover:underline"
                                    >
                                        Daftar gratis sekarang
                                    </button>
                                </p>
                            ) : (
                                <p>
                                    Sudah punya akun organisasi?{' '}
                                    <button
                                        type="button"
                                        onClick={() => setMode('masuk')}
                                        className="inline-flex min-h-[44px] items-center font-medium text-[var(--lp-lavender)] hover:underline"
                                    >
                                        Masuk ke akun Anda
                                    </button>
                                </p>
                            )}
                        </div>
                    </div>
                </main>
            </div>
        </>
    );
}
