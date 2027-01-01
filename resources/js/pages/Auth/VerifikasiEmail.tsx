import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import type { FormEvent } from 'react';
import AuthLayout from '../../layouts/AuthLayout';
import type { SharedProps } from '../../types';

interface VerifikasiEmailProps {
    email: string;
}

export default function VerifikasiEmail({ email }: VerifikasiEmailProps) {
    const { props } = usePage<SharedProps>();
    const status = props.status ?? null;
    const form = useForm({});

    const onResend = (event: FormEvent) => {
        event.preventDefault();
        form.post('/verifikasi-email');
    };

    return (
        <>
            <Head title="Verifikasi email · Ranavault" />
            <AuthLayout
                title="Periksa email Anda"
                subtitle={`Kami mengirim tautan verifikasi ke ${email}. Verifikasi dibutuhkan sebelum mengundang panitia baru atau menerbitkan event.`}
            >
                {status ? (
                    <div
                        role="status"
                        className="mb-5 rounded-[10px] border border-[#245242] bg-[#10241C] px-3.5 py-2.5 text-[14px] text-[var(--lp-mint)]"
                    >
                        {status}
                    </div>
                ) : null}

                <form onSubmit={onResend}>
                    <button
                        type="submit"
                        disabled={form.processing}
                        className="lp-btn-pill w-full"
                    >
                        {form.processing ? 'Mengirim ulang...' : 'Kirim ulang tautan verifikasi'}
                    </button>
                </form>

                <div className="mt-4 flex flex-col gap-2.5 sm:flex-row sm:justify-between">
                    <Link href="/dashboard" className="lp-btn-ghost flex-1">
                        Kembali ke dashboard
                    </Link>
                    <button
                        type="button"
                        onClick={() => router.post('/keluar')}
                        className="lp-btn-ghost flex-1"
                    >
                        Keluar
                    </button>
                </div>
            </AuthLayout>
        </>
    );
}
