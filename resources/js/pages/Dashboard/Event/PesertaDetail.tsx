import { Head, Link, router, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';
import FigCraftEventShell from '../../../components/events/FigCraftEventShell';
import type { EventSummaryRecord } from '../../../layouts/EventLayout';
import type {
    AnswerRecord,
    HistoryRecord,
    PaymentRecord,
    PrivateFileRecord,
    SharedProps,
    SubmissionRecord,
    TeamMemberRecord,
} from '../../../types';

interface PesertaDetailProps {
    event: EventSummaryRecord;
    registration: {
        id: number;
        nomor_pendaftaran: string;
        nama: string;
        email: string;
        whatsapp: string | null;
        asal_instansi: string | null;
        status: string;
        harga_saat_daftar: number;
        kode_unik: number;
        total_amount: number;
        persetujuan_data: boolean;
        di_bawah_umur: boolean;
        persetujuan_wali: boolean;
        nama_wali: string | null;
        created_at_wib: string;
        kedaluwarsa_wib: string;
    };
    category: { id: number; nama: string; jenis: string } | null;
    team: { id: number; nama_tim: string; asal_instansi: string } | null;
    members: TeamMemberRecord[];
    answers: AnswerRecord[];
    files: PrivateFileRecord[];
    payments: PaymentRecord[];
    submission?: SubmissionRecord | null;
    history: HistoryRecord[];
    canVerify: boolean;
    canCancel: boolean;
    pendingVerificationCount: number;
    portalBase: string;
    portalScheme?: string;
}

function formatRupiah(amount: number): string {
    if (amount <= 0) return 'Gratis';
    return 'Rp' + amount.toLocaleString('id-ID');
}

function formatBytes(bytes: number): string {
    if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

function detailStatusPill(status: string): { label: string; bg: string; fg: string } {
    switch (status) {
        case 'menunggu_verifikasi':
            return { label: 'Menunggu Verifikasi', bg: '#FBE180', fg: '#0C0C0F' };
        case 'lunas':
            return { label: 'Lunas', bg: '#A6E8CD', fg: '#0C0C0F' };
        case 'menunggu_bayar':
            return { label: 'Menunggu Pembayaran', bg: '#DAC6F9', fg: '#0C0C0F' };
        case 'ditolak':
            return { label: 'Ditolak', bg: '#FCA5A5', fg: '#0C0C0F' };
        case 'kedaluwarsa':
            return { label: 'Kedaluwarsa', bg: '#262830', fg: '#FEFFFF' };
        case 'dibatalkan':
            return { label: 'Dibatalkan', bg: '#262830', fg: '#FEFFFF' };
        default:
            return { label: status, bg: '#262830', fg: '#FEFFFF' };
    }
}

export default function PesertaDetail({
    event,
    registration,
    category,
    team,
    members,
    answers,
    files,
    payments,
    submission,
    history,
    canVerify,
    canCancel,
    pendingVerificationCount,
    portalBase,
    portalScheme,
}: PesertaDetailProps) {
    const page = usePage<SharedProps>();
    const fieldErrors = page.props.errors ?? {};

    const [reason, setReason] = useState('');
    const [busy, setBusy] = useState(false);
    const [zoomUrl, setZoomUrl] = useState<string | null>(null);
    const [confirmCancel, setConfirmCancel] = useState(false);

    const zoomTriggerRef = useRef<HTMLButtonElement | null>(null);
    const zoomCloseRef = useRef<HTMLButtonElement | null>(null);
    const cancelTriggerRef = useRef<HTMLButtonElement | null>(null);
    const cancelConfirmBtnRef = useRef<HTMLButtonElement | null>(null);
    const wasConfirmCancelOpen = useRef(false);

    useEffect(() => {
        if (!zoomUrl) return;
        zoomCloseRef.current?.focus();
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape') {
                setZoomUrl(null);
                zoomTriggerRef.current?.focus();
            }
        };
        document.addEventListener('keydown', onKey);
        return () => document.removeEventListener('keydown', onKey);
    }, [zoomUrl]);

    useEffect(() => {
        if (confirmCancel) {
            wasConfirmCancelOpen.current = true;
            cancelConfirmBtnRef.current?.focus();
            const onKey = (e: KeyboardEvent) => {
                if (e.key === 'Escape') setConfirmCancel(false);
            };
            document.addEventListener('keydown', onKey);
            return () => document.removeEventListener('keydown', onKey);
        } else if (wasConfirmCancelOpen.current) {
            wasConfirmCancelOpen.current = false;
            cancelTriggerRef.current?.focus();
        }
    }, [confirmCancel]);

    const pill = detailStatusPill(registration.status);
    const headingTitle = team ? team.nama_tim : registration.nama;
    const latestPayment = payments[0] ?? null;
    const instansi = team?.asal_instansi ?? registration.asal_instansi ?? '-';

    const handleApprove = () => {
        setBusy(true);
        router.post(
            `/dashboard/event/${event.id}/peserta/${registration.id}/setujui`,
            {},
            {
                preserveScroll: true,
                onFinish: () => setBusy(false),
            },
        );
    };

    const handleReject = () => {
        setBusy(true);
        router.post(
            `/dashboard/event/${event.id}/peserta/${registration.id}/tolak`,
            { alasan_tolak: reason },
            {
                preserveScroll: true,
                onFinish: () => setBusy(false),
            },
        );
    };

    const handleCancel = () => {
        setBusy(true);
        router.post(
            `/dashboard/event/${event.id}/peserta/${registration.id}/batalkan`,
            {},
            {
                preserveScroll: true,
                onFinish: () => {
                    setBusy(false);
                    setConfirmCancel(false);
                },
            },
        );
    };

    return (
        <>
            <Head title={`${headingTitle} | ${event.judul}`} />
            <FigCraftEventShell
                event={event}
                activeNav="peserta"
                pendingVerificationCount={pendingVerificationCount}
                portalBase={portalBase}
                portalScheme={portalScheme}
            >
                <div className="mb-6">
                    <Link
                        href={`/dashboard/event/${event.id}/peserta`}
                        className="inline-flex min-h-[44px] items-center text-[14px] font-medium text-[#DAC6F9] hover:text-[#FEFFFF] focus-visible:outline-[#DAC6F9]"
                    >
                        &larr; Kembali ke Peserta
                    </Link>

                    <div className="mt-2 flex flex-wrap items-center gap-3">
                        <h1
                            className="text-[34px] leading-tight font-normal tracking-[-0.01em] text-[#FEFFFF] sm:text-[42px]"
                            style={{ fontFamily: 'var(--font-display)' }}
                        >
                            {headingTitle}
                        </h1>
                        <span
                            className="inline-flex items-center rounded-full px-3.5 py-1 text-[13px] font-semibold"
                            style={{ backgroundColor: pill.bg, color: pill.fg }}
                        >
                            {pill.label}
                        </span>
                    </div>

                    <p
                        className="mt-2 text-[13px] text-[#AFB0B2]"
                        style={{ fontFamily: 'var(--font-mono)' }}
                    >
                        {registration.nomor_pendaftaran} &middot; {category?.nama ?? '-'} &middot;{' '}
                        {instansi}
                    </p>
                </div>

                <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_380px]">
                    <div className="min-w-0 space-y-5">
                        <section className="rounded-[14px] border border-[#1E2024] bg-[#131417] p-5">
                            <h2
                                className="mb-4 text-[24px] font-normal text-[#FEFFFF]"
                                style={{ fontFamily: 'var(--font-display)' }}
                            >
                                {team ? `Anggota Tim (${members.length} orang)` : 'Data Peserta'}
                            </h2>
                            {team ? (
                                <ul className="divide-y divide-[#1E2024]">
                                    {members.map((m) => (
                                        <li
                                            key={m.id}
                                            className="flex items-start justify-between gap-3 py-3 first:pt-0 last:pb-0"
                                        >
                                            <div className="min-w-0">
                                                <p className="font-medium text-[#FEFFFF]">{m.nama}</p>
                                                <p
                                                    className="mt-0.5 break-all text-[12px] text-[#AFB0B2]"
                                                    style={{ fontFamily: 'var(--font-mono)' }}
                                                >
                                                    {m.email} &middot; {m.whatsapp}
                                                </p>
                                            </div>
                                            <span
                                                className={`shrink-0 rounded-full px-3 py-1 text-[12px] font-semibold ${
                                                    m.peran === 'ketua'
                                                        ? 'bg-[#DAC6F9] text-[#0C0C0F]'
                                                        : 'border border-[#262830] bg-[#090A0C] text-[#FEFFFF]'
                                                }`}
                                            >
                                                {m.peran === 'ketua' ? 'Ketua' : 'Anggota'}
                                            </span>
                                        </li>
                                    ))}
                                </ul>
                            ) : (
                                <dl className="grid gap-3 text-[14px] sm:grid-cols-2">
                                    <div>
                                        <dt className="text-[#AFB0B2]">Nama lengkap</dt>
                                        <dd className="mt-0.5 font-medium text-[#FEFFFF]">
                                            {registration.nama}
                                        </dd>
                                    </div>
                                    <div>
                                        <dt className="text-[#AFB0B2]">Email</dt>
                                        <dd
                                            className="mt-0.5 break-all text-[#FEFFFF]"
                                            style={{ fontFamily: 'var(--font-mono)' }}
                                        >
                                            {registration.email}
                                        </dd>
                                    </div>
                                    <div>
                                        <dt className="text-[#AFB0B2]">WhatsApp</dt>
                                        <dd
                                            className="mt-0.5 text-[#FEFFFF]"
                                            style={{ fontFamily: 'var(--font-mono)' }}
                                        >
                                            {registration.whatsapp ?? '-'}
                                        </dd>
                                    </div>
                                    <div>
                                        <dt className="text-[#AFB0B2]">Asal instansi</dt>
                                        <dd className="mt-0.5 text-[#FEFFFF]">{instansi}</dd>
                                    </div>
                                </dl>
                            )}
                        </section>

                        {answers.length > 0 ? (
                            <section className="rounded-[14px] border border-[#1E2024] bg-[#131417] p-5">
                                <h2
                                    className="mb-4 text-[24px] font-normal text-[#FEFFFF]"
                                    style={{ fontFamily: 'var(--font-display)' }}
                                >
                                    Jawaban Formulir
                                </h2>
                                <dl className="divide-y divide-[#1E2024] text-[14px]">
                                    {answers.map((ans) => (
                                        <div key={ans.id} className="py-3 first:pt-0 last:pb-0">
                                            <dt className="text-[13px] text-[#AFB0B2]">{ans.label}</dt>
                                            <dd className="mt-1 whitespace-pre-wrap text-[#FEFFFF]">
                                                {ans.value || '-'}
                                            </dd>
                                        </div>
                                    ))}
                                </dl>
                            </section>
                        ) : null}

                        <section className="rounded-[14px] border border-[#1E2024] bg-[#131417] p-5">
                            <h2
                                className="mb-1 text-[24px] font-normal text-[#FEFFFF]"
                                style={{ fontFamily: 'var(--font-display)' }}
                            >
                                Berkas Persyaratan (Privat)
                            </h2>
                            <p className="mb-4 text-[13px] text-[#AFB0B2]">
                                Disimpan privat dan hanya dapat dibuka peninjau event ini.
                            </p>
                            {files.length === 0 ? (
                                <p className="text-[14px] text-[#AFB0B2]">
                                    Tidak ada berkas persyaratan yang dilampirkan.
                                </p>
                            ) : (
                                <ul className="space-y-2.5">
                                    {files.map((f) => (
                                        <li
                                            key={f.id}
                                            className="flex flex-wrap items-center justify-between gap-3 rounded-[10px] border border-[#1E2024] bg-[#090A0C] px-4 py-3"
                                        >
                                            <div className="min-w-0">
                                                <p className="truncate text-[13px] font-medium text-[#FEFFFF]">
                                                    {f.label}
                                                </p>
                                                <p
                                                    className="truncate text-[12px] text-[#AFB0B2]"
                                                    style={{ fontFamily: 'var(--font-mono)' }}
                                                >
                                                    {f.original_name} &middot; {formatBytes(f.size_bytes)}
                                                </p>
                                            </div>
                                            <a
                                                href={`/dashboard/event/${event.id}/peserta/${registration.id}/berkas/${f.id}`}
                                                className="inline-flex min-h-[44px] shrink-0 items-center rounded-full border border-[#262830] bg-[#131417] px-4 text-[13px] font-medium text-[#FEFFFF] hover:border-[#3E414C] focus-visible:outline-[#DAC6F9]"
                                            >
                                                Buka
                                            </a>
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </section>

                        {submission ? (
                            <section className="rounded-[14px] border border-[#1E2024] bg-[#131417] p-5">
                                <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                                    <h2
                                        className="text-[24px] font-normal text-[#FEFFFF]"
                                        style={{ fontFamily: 'var(--font-display)' }}
                                    >
                                        Karya Peserta
                                    </h2>
                                    {submission.dikunci_pada_wib ? (
                                        <span className="rounded-full bg-[#262830] px-3 py-1 text-[12px] font-semibold text-[#FBE180]">
                                            Terkunci
                                        </span>
                                    ) : null}
                                </div>
                                <p className="text-[16px] font-medium text-[#FEFFFF]">
                                    {submission.judul}
                                </p>
                                {submission.deskripsi ? (
                                    <p className="mt-1.5 whitespace-pre-wrap text-[14px] text-[#AFB0B2]">
                                        {submission.deskripsi}
                                    </p>
                                ) : null}
                                {submission.dikumpulkan_pada_wib ? (
                                    <p
                                        className="mt-2 text-[12px] text-[#AFB0B2]"
                                        style={{ fontFamily: 'var(--font-mono)' }}
                                    >
                                        Dikumpulkan: {submission.dikumpulkan_pada_wib}
                                    </p>
                                ) : null}
                                {submission.tautan_eksternal && /^https?:\/\//i.test(submission.tautan_eksternal) ? (
                                    <p className="mt-3 break-all text-[14px]">
                                        <a
                                            href={submission.tautan_eksternal}
                                            target="_blank"
                                            rel="noopener noreferrer"
                                            className="text-[#DAC6F9] underline underline-offset-4 hover:text-[#FEFFFF]"
                                        >
                                            {submission.tautan_eksternal}
                                        </a>
                                    </p>
                                ) : null}
                                {submission.has_file ? (
                                    <div className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-[10px] border border-[#1E2024] bg-[#090A0C] px-4 py-3">
                                        <div className="min-w-0">
                                            <p className="truncate text-[13px] font-medium text-[#FEFFFF]">
                                                {submission.original_name ?? 'berkas-karya'}
                                            </p>
                                            <p
                                                className="truncate text-[12px] text-[#A6E8CD]"
                                                style={{ fontFamily: 'var(--font-mono)' }}
                                            >
                                                {formatBytes(submission.size_bytes)} &middot; Tersimpan privat
                                            </p>
                                        </div>
                                        <a
                                            href={`/dashboard/event/${event.id}/peserta/${registration.id}/karya/${submission.id}`}
                                            className="inline-flex min-h-[44px] shrink-0 items-center rounded-full border border-[#262830] bg-[#131417] px-4 text-[13px] font-medium text-[#FEFFFF] hover:border-[#3E414C] focus-visible:outline-[#DAC6F9]"
                                        >
                                            Unduh Berkas Karya
                                        </a>
                                    </div>
                                ) : null}
                            </section>
                        ) : null}

                        <section className="rounded-[14px] border border-[#1E2024] bg-[#131417] p-5">
                            <h2
                                className="mb-3 text-[24px] font-normal text-[#FEFFFF]"
                                style={{ fontFamily: 'var(--font-display)' }}
                            >
                                Persetujuan Data
                            </h2>
                            <p className="text-[14px] text-[#FEFFFF]">
                                Persetujuan penggunaan data:{' '}
                                <strong>{registration.persetujuan_data ? 'Disetujui' : 'Belum'}</strong>
                            </p>
                            {registration.di_bawah_umur ? (
                                <p className="mt-1.5 text-[14px] text-[#FBE180]">
                                    Peserta di bawah 18 tahun. Wali:{' '}
                                    <strong>{registration.nama_wali ?? '-'}</strong> (
                                    {registration.persetujuan_wali ? 'Disetujui' : 'Belum disetujui'})
                                </p>
                            ) : null}
                        </section>

                        <section className="rounded-[14px] border border-[#1E2024] bg-[#131417] p-5">
                            <h2
                                className="mb-4 text-[24px] font-normal text-[#FEFFFF]"
                                style={{ fontFamily: 'var(--font-display)' }}
                            >
                                Riwayat
                            </h2>
                            {history.length === 0 ? (
                                <p className="text-[14px] text-[#AFB0B2]">Belum ada catatan riwayat.</p>
                            ) : (
                                <ul className="space-y-2.5 text-[13px]">
                                    {history.map((item) => (
                                        <li key={item.id} className="flex flex-wrap gap-x-4 gap-y-0.5">
                                            <span
                                                className="shrink-0 text-[#AFB0B2]"
                                                style={{ fontFamily: 'var(--font-mono)' }}
                                            >
                                                {item.created_at_wib}
                                            </span>
                                            <span className="text-[#FEFFFF]">{item.ringkasan}</span>
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </section>
                    </div>

                    <div className="min-w-0">
                        <section className="rounded-[14px] border border-[#1E2024] bg-[#131417] p-5 lg:sticky lg:top-6">
                            <div className="flex flex-wrap items-baseline justify-between gap-2">
                                <h2
                                    className="text-[24px] font-normal text-[#FEFFFF]"
                                    style={{ fontFamily: 'var(--font-display)' }}
                                >
                                    Bukti Pembayaran
                                </h2>
                                <span
                                    className="text-[20px] font-semibold text-[#FBE180]"
                                    style={{ fontFamily: 'var(--font-mono)' }}
                                >
                                    {formatRupiah(registration.total_amount)}
                                </span>
                            </div>

                            {latestPayment ? (
                                <p className="mt-1 text-[13px] text-[#AFB0B2]">
                                    {latestPayment.metode === 'qris'
                                        ? 'QRIS'
                                        : latestPayment.metode === 'gratis'
                                          ? 'Gratis'
                                          : 'Transfer Bank'}{' '}
                                    &middot; {latestPayment.created_at_wib}
                                </p>
                            ) : (
                                <p className="mt-1 text-[13px] text-[#AFB0B2]">
                                    Belum ada bukti pembayaran diunggah. Tenggat: {registration.kedaluwarsa_wib}
                                </p>
                            )}

                            <div className="mt-4 space-y-2 rounded-[10px] border border-[#1E2024] bg-[#090A0C] p-3.5 text-[13px]">
                                <div className="flex justify-between gap-2">
                                    <span className="text-[#AFB0B2]">Biaya pendaftaran</span>
                                    <span
                                        className="text-[#FEFFFF]"
                                        style={{ fontFamily: 'var(--font-mono)' }}
                                    >
                                        {formatRupiah(registration.harga_saat_daftar)}
                                    </span>
                                </div>
                                <div className="flex justify-between gap-2">
                                    <span className="text-[#AFB0B2]">Kode unik</span>
                                    <span
                                        className="text-[#FEFFFF]"
                                        style={{ fontFamily: 'var(--font-mono)' }}
                                    >
                                        {String(registration.kode_unik).padStart(3, '0')}
                                    </span>
                                </div>
                                <div className="flex justify-between gap-2 border-t border-[#1E2024] pt-2">
                                    <span className="font-medium text-[#FEFFFF]">
                                        Nominal yang harus masuk
                                    </span>
                                    <span
                                        className="font-semibold text-[#A6E8CD]"
                                        style={{ fontFamily: 'var(--font-mono)' }}
                                    >
                                        {formatRupiah(registration.total_amount)}
                                    </span>
                                </div>
                            </div>

                            {latestPayment && latestPayment.has_file ? (
                                <div className="mt-4">
                                    {latestPayment.is_image ? (
                                        <div className="overflow-hidden rounded-[10px] border border-[#1E2024] bg-[#090A0C]">
                                            <img
                                                src={`/dashboard/event/${event.id}/peserta/${registration.id}/bukti/${latestPayment.id}?inline=1`}
                                                alt="Bukti pembayaran peserta"
                                                className="max-h-[260px] w-full object-contain"
                                            />
                                            <div className="flex items-center justify-between border-t border-[#1E2024] px-3 py-2 text-[12px]">
                                                <span
                                                    className="text-[#AFB0B2]"
                                                    style={{ fontFamily: 'var(--font-mono)' }}
                                                >
                                                    bukti-{latestPayment.id}
                                                </span>
                                                <button
                                                    ref={zoomTriggerRef}
                                                    type="button"
                                                    onClick={() =>
                                                        setZoomUrl(
                                                            `/dashboard/event/${event.id}/peserta/${registration.id}/bukti/${latestPayment.id}?inline=1`,
                                                        )
                                                    }
                                                    className="inline-flex min-h-[44px] items-center px-2 font-medium text-[#DAC6F9] hover:text-[#FEFFFF] focus-visible:outline-[#DAC6F9]"
                                                >
                                                    Perbesar
                                                </button>
                                            </div>
                                        </div>
                                    ) : (
                                        <a
                                            href={`/dashboard/event/${event.id}/peserta/${registration.id}/bukti/${latestPayment.id}`}
                                            className="inline-flex min-h-[44px] w-full items-center justify-center rounded-[10px] border border-[#262830] bg-[#090A0C] px-4 text-[14px] font-medium text-[#FEFFFF] hover:border-[#3E414C] focus-visible:outline-[#DAC6F9]"
                                        >
                                            Unduh Bukti Pembayaran (PDF)
                                        </a>
                                    )}
                                </div>
                            ) : null}

                            {latestPayment?.alasan_tolak ? (
                                <div className="mt-4 rounded-[10px] border border-[#FCA5A5]/40 bg-[#2A1215] p-3 text-[13px] text-[#FCA5A5]">
                                    <p className="font-semibold">Alasan penolakan sebelumnya</p>
                                    <p className="mt-1">{latestPayment.alasan_tolak}</p>
                                </div>
                            ) : null}

                            {canVerify ? (
                                <div className="mt-5 space-y-3 border-t border-[#1E2024] pt-4">
                                    <div>
                                        <label
                                            htmlFor="alasan-tolak"
                                            className="mb-1.5 block text-[13px] text-[#AFB0B2]"
                                        >
                                            Alasan penolakan (wajib jika menolak)
                                        </label>
                                        <textarea
                                            id="alasan-tolak"
                                            rows={2}
                                            maxLength={500}
                                            value={reason}
                                            onChange={(e) => setReason(e.target.value)}
                                            placeholder="Misalnya: nominal kurang atau gambar tidak terbaca"
                                            className="w-full rounded-[10px] border border-[#262830] bg-[#090A0C] px-3 py-2.5 text-[16px] text-[#FEFFFF] placeholder:text-[#8E9299] focus-visible:outline-[#DAC6F9]"
                                        />
                                        {fieldErrors.alasan_tolak ? (
                                            <p role="alert" className="mt-1 text-[13px] text-[#FCA5A5]">
                                                {fieldErrors.alasan_tolak}
                                            </p>
                                        ) : null}
                                    </div>
                                    <button
                                        type="button"
                                        disabled={busy}
                                        onClick={handleApprove}
                                        className="inline-flex min-h-[46px] w-full items-center justify-center rounded-full bg-[#A6E8CD] px-5 text-[15px] font-semibold text-[#0C0C0F] hover:bg-[#8FE0BE] disabled:cursor-not-allowed disabled:opacity-50 focus-visible:outline-[#FEFFFF]"
                                    >
                                        Setujui Pendaftaran
                                    </button>
                                    <button
                                        type="button"
                                        disabled={busy}
                                        onClick={handleReject}
                                        className="inline-flex min-h-[46px] w-full items-center justify-center rounded-full border border-[#FCA5A5]/50 bg-[#2A1215] px-5 text-[14px] font-semibold text-[#FCA5A5] hover:border-[#FCA5A5] disabled:cursor-not-allowed disabled:opacity-50 focus-visible:outline-[#FCA5A5]"
                                    >
                                        Tolak dengan Alasan
                                    </button>
                                </div>
                            ) : null}

                            {canCancel ? (
                                <div className="mt-4 border-t border-[#1E2024] pt-4">
                                    {!confirmCancel ? (
                                        <button
                                            ref={cancelTriggerRef}
                                            type="button"
                                            disabled={busy}
                                            onClick={() => setConfirmCancel(true)}
                                            className="inline-flex min-h-[44px] w-full items-center justify-center rounded-full border border-[#262830] bg-[#090A0C] px-4 text-[14px] font-medium text-[#FCA5A5] hover:border-[#FCA5A5]/60 focus-visible:outline-[#FCA5A5]"
                                        >
                                            Batalkan &amp; Lepas Kuota
                                        </button>
                                    ) : (
                                        <div className="space-y-2 rounded-[10px] border border-[#FCA5A5]/40 bg-[#2A1215] p-3">
                                            <p className="text-[13px] text-[#FCA5A5]">
                                                Yakin membatalkan pendaftaran ini dan melepas kuota kembali?
                                            </p>
                                            <div className="flex gap-2">
                                                <button
                                                    ref={cancelConfirmBtnRef}
                                                    type="button"
                                                    disabled={busy}
                                                    onClick={handleCancel}
                                                    className="inline-flex min-h-[44px] flex-1 items-center justify-center rounded-full bg-[#FCA5A5] px-3 text-[13px] font-semibold text-[#0C0C0F]"
                                                >
                                                    Ya, Batalkan
                                                </button>
                                                <button
                                                    type="button"
                                                    disabled={busy}
                                                    onClick={() => setConfirmCancel(false)}
                                                    className="inline-flex min-h-[44px] flex-1 items-center justify-center rounded-full border border-[#262830] bg-[#090A0C] px-3 text-[13px] font-medium text-[#FEFFFF]"
                                                >
                                                    Kembali
                                                </button>
                                            </div>
                                        </div>
                                    )}
                                </div>
                            ) : null}
                        </section>
                    </div>
                </div>

                {zoomUrl ? (
                    <div
                        role="dialog"
                        aria-modal="true"
                        aria-label="Pratinjau bukti pembayaran"
                        className="fixed inset-0 z-50 flex items-center justify-center bg-black/85 p-4"
                        onClick={() => {
                            setZoomUrl(null);
                            zoomTriggerRef.current?.focus();
                        }}
                    >
                        <div
                            className="relative max-h-[90dvh] max-w-[90vw]"
                            onClick={(e) => e.stopPropagation()}
                        >
                            <button
                                ref={zoomCloseRef}
                                type="button"
                                onClick={() => {
                                    setZoomUrl(null);
                                    zoomTriggerRef.current?.focus();
                                }}
                                className="mb-3 ml-auto flex min-h-[44px] items-center rounded-full border border-[#262830] bg-[#131417] px-5 text-[14px] font-medium text-[#FEFFFF] focus-visible:outline-[#DAC6F9]"
                            >
                                Tutup (Esc)
                            </button>
                            <img
                                src={zoomUrl}
                                alt="Pratinjau bukti pembayaran ukuran penuh"
                                className="max-h-[80dvh] max-w-full rounded-[12px] border border-[#262830] object-contain"
                            />
                        </div>
                    </div>
                ) : null}
            </FigCraftEventShell>
        </>
    );
}
