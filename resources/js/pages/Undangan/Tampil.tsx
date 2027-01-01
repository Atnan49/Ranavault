import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import AuthLayout from '../../layouts/AuthLayout';
import type { SharedProps } from '../../types';

interface UndanganProps {
    kode: string;
    invitation: {
        org_name: string;
        role: string;
        role_label: string;
        status: 'berlaku' | 'kedaluwarsa' | 'dibatalkan' | 'sudah_dipakai' | string;
    };
    loggedIn: boolean;
}

const STATUS_LABEL: Record<string, string> = {
    berlaku: 'Berlaku',
    kedaluwarsa: 'Kedaluwarsa',
    dibatalkan: 'Dibatalkan',
    sudah_dipakai: 'Sudah dipakai',
};

export default function UndanganTampil({ kode, invitation, loggedIn }: UndanganProps) {
    const { props } = usePage<SharedProps>();
    const [errorMsg, setErrorMsg] = useState<string | null>(null);
    const form = useForm({});
    const statusText = STATUS_LABEL[invitation.status] ?? invitation.status;
    const isValid = invitation.status === 'berlaku';

    const onAccept = (event: FormEvent) => {
        event.preventDefault();
        setErrorMsg(null);
        form.post(`/undangan/${encodeURIComponent(kode)}/terima`, {
            onError: (errors) => {
                setErrorMsg(
                    Object.values(errors)[0] ??
                        'Undangan tidak dapat diterima saat ini. Coba muat ulang halaman.',
                );
            },
        });
    };

    const flashStatus = props.status ?? null;

    return (
        <>
            <Head title={`Undangan · ${invitation.org_name}`} />
            <AuthLayout
                title={`Undangan ke ${invitation.org_name}`}
                subtitle="Periksa peran yang ditawarkan sebelum bergabung ke organisasi."
            >
                <dl className="space-y-3 rounded-[var(--radius-control)] border border-[var(--line)] bg-[var(--bg-subtle)] p-4 text-[14px]">
                    <div className="flex items-center justify-between gap-4">
                        <dt className="text-[var(--ink-muted)]">Organisasi</dt>
                        <dd className="min-w-0 break-words text-right font-medium text-[var(--ink)]">
                            {invitation.org_name}
                        </dd>
                    </div>
                    <div className="flex items-center justify-between gap-4">
                        <dt className="text-[var(--ink-muted)]">Peran</dt>
                        <dd className="font-medium text-[var(--ink)]">{invitation.role_label}</dd>
                    </div>
                    <div className="flex items-center justify-between gap-4">
                        <dt className="text-[var(--ink-muted)]">Status</dt>
                        <dd className="font-medium text-[var(--ink)]">{statusText}</dd>
                    </div>
                </dl>

                {flashStatus ? (
                    <div
                        role="status"
                        className="mt-4 rounded-[var(--radius-control)] border border-[#E6E8EB] bg-[var(--bg-subtle)] px-3.5 py-2.5 text-[14px] text-[var(--ink)]"
                    >
                        {flashStatus}
                    </div>
                ) : null}

                {errorMsg ? (
                    <div
                        role="alert"
                        className="mt-4 rounded-[var(--radius-control)] border border-[#F0B4AE] bg-[var(--danger-bg)] px-3.5 py-2.5 text-[14px] text-[var(--danger)]"
                    >
                        {errorMsg}
                    </div>
                ) : null}

                <div className="mt-6">
                    {!isValid ? (
                        <div className="space-y-3">
                            <p className="text-[14px] leading-relaxed text-[var(--ink-muted)]">
                                Tautan undangan ini sudah tidak dapat dipakai. Minta pemilik
                                organisasi untuk mengirim ulang undangan baru.
                            </p>
                            <Link href="/masuk" className="rv-btn-secondary w-full">
                                Ke halaman masuk
                            </Link>
                        </div>
                    ) : loggedIn ? (
                        <div className="space-y-3">
                            {props.auth?.user?.email ? (
                                <p className="text-[14px] text-[var(--ink-muted)]">
                                    Masuk sebagai{' '}
                                    <strong className="text-[var(--ink)]">
                                        {props.auth.user.email}
                                    </strong>
                                </p>
                            ) : null}
                            <form onSubmit={onAccept}>
                                <button
                                    type="submit"
                                    disabled={form.processing}
                                    className="rv-btn-primary w-full"
                                >
                                    {form.processing ? 'Memproses...' : 'Terima undangan'}
                                </button>
                            </form>
                            <button
                                type="button"
                                onClick={() => router.post('/keluar')}
                                className="rv-btn-secondary w-full"
                            >
                                Keluar &amp; ganti akun
                            </button>
                        </div>
                    ) : (
                        <Link
                            href={`/masuk?intended=/undangan/${encodeURIComponent(kode)}`}
                            className="rv-btn-primary w-full"
                        >
                            Masuk atau daftar untuk menerima
                        </Link>
                    )}
                </div>
            </AuthLayout>
        </>
    );
}
