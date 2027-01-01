import { Head, Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import AuthLayout from '../../layouts/AuthLayout';

interface ResetSandiProps {
    token: string;
    email: string;
}

export default function ResetSandi({ token, email }: ResetSandiProps) {
    const form = useForm({
        token,
        email,
        password: '',
        password_confirmation: '',
    });

    const onSubmit = (event: FormEvent) => {
        event.preventDefault();
        form.post('/reset-sandi');
    };

    return (
        <>
            <Head title="Buat kata sandi baru · Ranavault" />
            <AuthLayout
                title="Buat kata sandi baru"
                subtitle="Gunakan minimal 8 karakter yang sulit ditebak."
            >
                <form onSubmit={onSubmit} className="space-y-4">
                    <div>
                        <label
                            htmlFor="reset-email"
                            className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                        >
                            Email
                        </label>
                        <input
                            id="reset-email"
                            type="email"
                            autoComplete="username"
                            readOnly
                            value={form.data.email}
                            className="rv-input bg-[var(--bg-subtle)] text-[var(--ink-muted)]"
                        />
                        {form.errors.email ? (
                            <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                {form.errors.email}
                            </p>
                        ) : null}
                    </div>

                    <div>
                        <label
                            htmlFor="reset-password"
                            className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                        >
                            Kata sandi baru
                        </label>
                        <input
                            id="reset-password"
                            type="password"
                            autoComplete="new-password"
                            required
                            minLength={8}
                            value={form.data.password}
                            onChange={(e) => form.setData('password', e.target.value)}
                            className="rv-input"
                        />
                        {form.errors.password ? (
                            <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                {form.errors.password}
                            </p>
                        ) : null}
                    </div>

                    <div>
                        <label
                            htmlFor="reset-password-confirmation"
                            className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                        >
                            Ulangi kata sandi baru
                        </label>
                        <input
                            id="reset-password-confirmation"
                            type="password"
                            autoComplete="new-password"
                            required
                            minLength={8}
                            value={form.data.password_confirmation}
                            onChange={(e) =>
                                form.setData('password_confirmation', e.target.value)
                            }
                            className="rv-input"
                        />
                    </div>

                    <button
                        type="submit"
                        disabled={form.processing}
                        className="rv-btn-primary w-full"
                    >
                        {form.processing ? 'Menyimpan...' : 'Simpan kata sandi baru'}
                    </button>
                </form>

                <div className="mt-6 text-center">
                    <Link
                        href="/masuk"
                        className="inline-flex min-h-[44px] items-center text-[14px] font-medium text-[var(--accent)] hover:underline"
                    >
                        Kembali ke halaman masuk
                    </Link>
                </div>
            </AuthLayout>
        </>
    );
}
