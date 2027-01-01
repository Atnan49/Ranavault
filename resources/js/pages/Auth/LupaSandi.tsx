import { Head, Link, useForm, usePage } from '@inertiajs/react';
import type { FormEvent } from 'react';
import AuthLayout from '../../layouts/AuthLayout';
import type { SharedProps } from '../../types';

export default function LupaSandi() {
    const { props } = usePage<SharedProps>();
    const status = props.status ?? null;

    const form = useForm({
        email: '',
    });

    const onSubmit = (event: FormEvent) => {
        event.preventDefault();
        form.post('/lupa-sandi');
    };

    return (
        <>
            <Head title="Lupa kata sandi · Ranavault" />
            <AuthLayout
                title="Atur ulang kata sandi"
                subtitle="Masukkan email akun Anda. Kami akan mengirimkan tautan untuk membuat kata sandi baru."
            >
                {status ? (
                    <div
                        role="status"
                        className="mb-5 rounded-[10px] border border-[#245242] bg-[#10241C] px-3.5 py-2.5 text-[14px] text-[var(--lp-mint)]"
                    >
                        {status}
                    </div>
                ) : null}

                <form onSubmit={onSubmit} className="space-y-4">
                    <div>
                        <label
                            htmlFor="forgot-email"
                            className="mb-1.5 block text-[13px] font-medium text-[var(--lp-muted)]"
                        >
                            Email panitia
                        </label>
                        <input
                            id="forgot-email"
                            type="email"
                            autoComplete="email"
                            required
                            value={form.data.email}
                            onChange={(e) => form.setData('email', e.target.value)}
                            className="lp-input"
                            placeholder="panitia@organisasi.id"
                        />
                        {form.errors.email ? (
                            <p className="mt-1.5 text-[13px] text-[#FCA5A5]">
                                {form.errors.email}
                            </p>
                        ) : null}
                    </div>

                    <button
                        type="submit"
                        disabled={form.processing}
                        className="lp-btn-pill w-full"
                    >
                        {form.processing ? 'Mengirim...' : 'Kirim tautan atur ulang'}
                    </button>
                </form>

                <div className="mt-5 text-center">
                    <Link
                        href="/masuk"
                        className="inline-flex min-h-[44px] items-center text-[14px] font-medium text-[var(--lp-lavender)] hover:underline"
                    >
                        Kembali ke halaman masuk
                    </Link>
                </div>
            </AuthLayout>
        </>
    );
}
