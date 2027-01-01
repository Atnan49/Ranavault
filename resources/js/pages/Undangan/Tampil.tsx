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
                badge="Undangan panitia"
                title={`Bergabung dengan ${invitation.org_name}`}
                subtitle="Periksa peran yang ditawarkan sebelum bergabung ke organisasi."
            >
                <dl className="space-y-3 rounded-[12px] border border-[var(--lp-border-soft)] bg-[var(--lp-bg)] p-4 text-[14px]">
                    <div className="flex items-center justify-between gap-4">
                        <dt className="text-[var(--lp-muted)]">Organisasi</dt>
                        <dd className="min-w-0 break-words text-right font-medium text-[var(--lp-ink)]">
                            {invitation.org_name}
                        </dd>
                    </div>
                    <div className="flex items-center justify-between gap-4">
                        <dt className="text-[var(--lp-muted)]">Peran Anda</dt>
                        <dd className="font-medium text-[var(--lp-ink)]">
                            {invitation.role_label}
                        </dd>
                    </div>
                    <div className="flex items-center justify-between gap-4">
                        <dt className="text-[var(--lp-muted)]">Status</dt>
                        <dd className="font-medium text-[var(--lp-ink)]">{statusText}</dd>
                    </div>
                </dl>

                {flashStatus ? (
                    <div
                        role="status"
                        className="mt-4 rounded-[10px] border border-[#245242] bg-[#10241C] px-3.5 py-2.5 text-[14px] text-[var(--lp-mint)]"
                    >
                        {flashStatus}
                    </div>
                ) : null}

                {errorMsg ? (
                    <div
                        role="alert"
                        className="mt-4 rounded-[10px] border border-[#5A2429] bg-[#2A1215] px-3.5 py-2.5 text-[14px] text-[#FCA5A5]"
                    >
                        {errorMsg}
                    </div>
                ) : null}

                <div className="mt-6">
                    {!isValid ? (
                        <div className="space-y-3">
                            <p className="text-[14px] leading-relaxed text-[var(--lp-muted)]">
                                Tautan undangan ini sudah tidak dapat dipakai. Minta pemilik
                                organisasi untuk mengirim ulang undangan baru.
                            </p>
                            <Link href="/masuk" className="lp-btn-ghost w-full">
                                Ke halaman masuk
                            </Link>
                        </div>
                    ) : loggedIn ? (
                        <div className="space-y-3">
                            {props.auth?.user?.email ? (
                                <p className="text-[14px] text-[var(--lp-muted)]">
                                    Masuk sebagai{' '}
                                    <strong className="text-[var(--lp-ink)]">
                                        {props.auth.user.email}
                                    </strong>
                                </p>
                            ) : null}
                            <form onSubmit={onAccept}>
                                <button
                                    type="submit"
                                    disabled={form.processing}
                                    className="lp-btn-pill w-full"
                                >
                                    {form.processing ? 'Memproses...' : 'Terima Undangan'}
                                </button>
                            </form>
                            <button
                                type="button"
                                onClick={() => router.post('/keluar')}
                                className="lp-btn-ghost w-full"
                            >
                                Keluar &amp; ganti akun
                            </button>
                        </div>
                    ) : (
                        <Link
                            href={`/masuk?intended=/undangan/${encodeURIComponent(kode)}`}
                            className="lp-btn-pill w-full"
                        >
                            Masuk atau daftar untuk menerima
                        </Link>
                    )}
                </div>

                <p className="mt-5 text-[13px] text-[var(--lp-nav-muted)]">
                    Undangan berlaku 72 jam dan hanya dapat diterima oleh email yang diundang.
                </p>
            </AuthLayout>
        </>
    );
}
