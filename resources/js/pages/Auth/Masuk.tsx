import { Head, Link, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, type KeyboardEvent, useRef, useState } from 'react';
import AuthLayout from '../../layouts/AuthLayout';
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
            <Head title={mode === 'masuk' ? 'Masuk ke Ranavault' : 'Buat akun Ranavault'} />
            <AuthLayout
                title={mode === 'masuk' ? 'Masuk ke ruang panitia' : 'Buat akun panitia'}
                subtitle={
                    mode === 'masuk'
                        ? 'Kelola organisasi, anggota panitia, dan portal event Anda.'
                        : 'Organisasi pribadi langsung dibuat otomatis setelah Anda mendaftar.'
                }
            >
                {status ? (
                    <div
                        role="status"
                        className="mb-5 rounded-[var(--radius-control)] border border-[#E6E8EB] bg-[var(--bg-subtle)] px-3.5 py-2.5 text-[14px] text-[var(--ink)]"
                    >
                        {status}
                    </div>
                ) : null}

                {error ? (
                    <div
                        role="alert"
                        className="mb-5 rounded-[var(--radius-control)] border border-[#F0B4AE] bg-[var(--danger-bg)] px-3.5 py-2.5 text-[14px] text-[var(--danger)]"
                    >
                        {error}
                    </div>
                ) : null}

                <div
                    role="tablist"
                    aria-label="Pilih mode autentikasi"
                    className="mb-6 grid grid-cols-2 gap-1 rounded-[var(--radius-control)] bg-[var(--bg-subtle)] p-1"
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
                        className={`min-h-[44px] rounded-[6px] text-[14px] font-medium transition-colors ${
                            mode === 'masuk'
                                ? 'bg-[var(--bg)] text-[var(--ink)] shadow-xs'
                                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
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
                        className={`min-h-[44px] rounded-[6px] text-[14px] font-medium transition-colors ${
                            mode === 'daftar'
                                ? 'bg-[var(--bg)] text-[var(--ink)] shadow-xs'
                                : 'text-[var(--ink-muted)] hover:text-[var(--ink)]'
                        }`}
                    >
                        Daftar
                    </button>
                </div>

                <a
                    href="/auth/google/redirect"
                    className="rv-btn-secondary w-full"
                >
                    Lanjutkan dengan Google
                </a>

                <div className="my-5 flex items-center gap-3 text-[13px] text-[var(--ink-muted)]">
                    <span className="h-px flex-1 bg-[var(--line)]" aria-hidden="true" />
                    <span>atau dengan email</span>
                    <span className="h-px flex-1 bg-[var(--line)]" aria-hidden="true" />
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
                                className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                            >
                                Email
                            </label>
                            <input
                                id="login-email"
                                type="email"
                                autoComplete="email"
                                required
                                value={loginForm.data.email}
                                onChange={(e) => loginForm.setData('email', e.target.value)}
                                className="rv-input"
                                placeholder="nama@organisasi.id"
                            />
                            {loginForm.errors.email ? (
                                <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                    {loginForm.errors.email}
                                </p>
                            ) : null}
                        </div>

                        <div>
                            <div className="mb-1.5 flex items-center justify-between gap-2">
                                <label
                                    htmlFor="login-password"
                                    className="text-[14px] font-medium text-[var(--ink)]"
                                >
                                    Kata sandi
                                </label>
                                <Link
                                    href="/lupa-sandi"
                                    className="inline-flex min-h-[44px] items-center text-[13px] font-medium text-[var(--accent)] hover:underline"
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
                                onChange={(e) => loginForm.setData('password', e.target.value)}
                                className="rv-input"
                            />
                            {loginForm.errors.password ? (
                                <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                    {loginForm.errors.password}
                                </p>
                            ) : null}
                        </div>

                        <label className="flex min-h-[44px] items-center gap-2.5 text-[14px] text-[var(--ink-muted)]">
                            <input
                                type="checkbox"
                                checked={loginForm.data.remember}
                                onChange={(e) => loginForm.setData('remember', e.target.checked)}
                                className="h-4 w-4 rounded border-[#C8CDD4] accent-[var(--accent)]"
                            />
                            <span>Tetap masuk di perangkat ini</span>
                        </label>

                        <button
                            type="submit"
                            disabled={loginForm.processing}
                            className="rv-btn-primary w-full"
                        >
                            {loginForm.processing ? 'Memproses...' : 'Masuk'}
                        </button>
                    </form>
                ) : (
                    <form onSubmit={onSignupSubmit} className="space-y-4">
                        <div>
                            <label
                                htmlFor="signup-name"
                                className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                            >
                                Nama lengkap
                            </label>
                            <input
                                id="signup-name"
                                type="text"
                                autoComplete="name"
                                required
                                value={signupForm.data.name}
                                onChange={(e) => signupForm.setData('name', e.target.value)}
                                className="rv-input"
                                placeholder="Nama Anda"
                            />
                            {signupForm.errors.name ? (
                                <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                    {signupForm.errors.name}
                                </p>
                            ) : null}
                        </div>

                        <div>
                            <label
                                htmlFor="signup-email"
                                className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                            >
                                Email
                            </label>
                            <input
                                id="signup-email"
                                type="email"
                                autoComplete="email"
                                required
                                value={signupForm.data.email}
                                onChange={(e) => signupForm.setData('email', e.target.value)}
                                className="rv-input"
                                placeholder="nama@organisasi.id"
                            />
                            {signupForm.errors.email ? (
                                <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                    {signupForm.errors.email}
                                </p>
                            ) : null}
                        </div>

                        <div>
                            <label
                                htmlFor="signup-password"
                                className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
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
                                onChange={(e) => signupForm.setData('password', e.target.value)}
                                className="rv-input"
                                placeholder="Minimal 8 karakter"
                            />
                            {signupForm.errors.password ? (
                                <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                    {signupForm.errors.password}
                                </p>
                            ) : null}
                        </div>

                        <div>
                            <label
                                htmlFor="signup-password-confirmation"
                                className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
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
                                    signupForm.setData('password_confirmation', e.target.value)
                                }
                                className="rv-input"
                            />
                        </div>

                        <button
                            type="submit"
                            disabled={signupForm.processing}
                            className="rv-btn-primary w-full"
                        >
                            {signupForm.processing ? 'Membuat akun...' : 'Buat akun'}
                        </button>
                    </form>
                )}
                </div>
            </AuthLayout>
        </>
    );
}
