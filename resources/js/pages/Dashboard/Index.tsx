import { Head, Link, usePage } from '@inertiajs/react';
import { PillArrow } from '../../components/landing/FigCraftArt';
import DashboardLayout from '../../layouts/DashboardLayout';
import type { SharedProps } from '../../types';

interface EventItem {
    id: number;
    judul: string;
    subdomain: string;
    status: string;
    phase?: string;
    jenis?: string;
    tanggal_mulai?: string | null;
    tanggal_selesai?: string | null;
    pending_payment_count?: number;
    registered_count?: number;
    total_quota?: number;
}

interface MemberSummary {
    total: number;
    pemilik: number;
    admin_event: number;
    verifikator: number;
    petugas_check_in: number;
}

interface DashboardIndexProps {
    events: EventItem[];
    portalBase: string;
    canManageEvents?: boolean;
    memberSummary?: MemberSummary;
}

const JENIS_LABEL: Record<string, string> = {
    lomba: 'Lomba',
    seminar: 'Seminar',
    komunitas: 'Komunitas',
};

function eventBadgeStyle(status: string, phase?: string): { label: string; className: string } {
    if (status === 'diblokir' || phase === 'diblokir') {
        return { label: 'Diblokir', className: 'bg-[#FCA5A5] text-[#0C0C0F]' };
    }
    if (status === 'selesai' || phase === 'arsip') {
        return { label: 'Selesai', className: 'bg-[#262830] text-[#AFB0B2]' };
    }
    if (phase === 'tenggang') {
        return { label: 'Masa tenggang', className: 'bg-[#FBE180] text-[#0C0C0F]' };
    }
    if (status === 'terbit' || phase === 'buka') {
        return { label: 'Terbit', className: 'bg-[#A6E8CD] text-[#0C0C0F]' };
    }
    return { label: 'Draf', className: 'bg-[#DAC6F9] text-[#0C0C0F]' };
}

function formatRoleSummary(summary?: MemberSummary): string {
    if (!summary || summary.total === 0) {
        return 'Atur panitia dan peran organisasi Anda di halaman Organisasi.';
    }
    const parts: string[] = [];
    if (summary.pemilik > 0) parts.push(`${summary.pemilik} Pemilik`);
    if (summary.admin_event > 0) parts.push(`${summary.admin_event} Admin Event`);
    if (summary.verifikator > 0) parts.push(`${summary.verifikator} Verifikator`);
    if (summary.petugas_check_in > 0) parts.push(`${summary.petugas_check_in} Petugas Check-in`);
    return `${summary.total} panitia aktif (${parts.join(', ')}). Saat ganti kepengurusan, arsip event tahun lalu tetap utuh.`;
}

export default function DashboardIndex({
    events,
    portalBase,
    canManageEvents = false,
    memberSummary,
}: DashboardIndexProps) {
    const page = usePage<SharedProps>();
    const activeOrg = page.props.org?.active ?? null;
    const isOwner = activeOrg?.role === 'pemilik';
    const canCreate =
        canManageEvents || activeOrg?.role === 'pemilik' || activeOrg?.role === 'admin_event';

    const terbitCount = events.filter(
        (ev) => ev.status === 'terbit' || ev.phase === 'buka' || ev.phase === 'tenggang',
    ).length;
    const drafCount = events.filter((ev) => ev.status === 'draf' || ev.phase === 'draf').length;
    const totalPending = events.reduce((acc, ev) => acc + (ev.pending_payment_count ?? 0), 0);

    const headerRight = (
        <>
            <span className="inline-flex items-center rounded-full bg-[#A6E8CD] px-3 py-1 text-[12px] font-semibold text-[#0C0C0F]">
                {terbitCount} Terbit
            </span>
            <span className="inline-flex items-center rounded-full bg-[#DAC6F9] px-3 py-1 text-[12px] font-semibold text-[#0C0C0F]">
                {drafCount} Draf
            </span>
            <span
                className={`inline-flex items-center rounded-full px-3 py-1 text-[12px] font-semibold ${
                    totalPending > 0
                        ? 'bg-[#FBE180] text-[#0C0C0F]'
                        : 'border border-[#262830] bg-[#131417] text-[#AFB0B2]'
                }`}
            >
                {totalPending} Bukti Bayar Menunggu
            </span>
        </>
    );

    return (
        <>
            <Head title="Semua Event | Ranavault" />
            <DashboardLayout
                title="Semua Event"
                description={
                    activeOrg
                        ? `Kelola portal pendaftaran organisasi ${activeOrg.nama}.`
                        : 'Kelola portal pendaftaran organisasi aktif Anda.'
                }
                headerRight={headerRight}
            >
                {events.length === 0 ? (
                    <section className="rounded-[16px] border border-[#1E2024] bg-[#131417] px-6 py-14 text-center sm:px-10">
                        <h2 className="font-[family-name:var(--font-display)] text-[32px] font-normal leading-tight text-[#FEFFFF] sm:text-[38px]">
                            Belum ada event di organisasi ini
                        </h2>
                        <p className="mx-auto mt-3 max-w-[54ch] text-[15px] leading-relaxed text-[#AFB0B2]">
                            Buat draf event melalui 7 langkah terpandu untuk menyiapkan subdomain,
                            tampilan portal, kategori peserta, dan formulir pendaftaran.
                        </p>
                        <div className="mt-7 flex flex-wrap justify-center gap-3">
                            {canCreate ? (
                                <Link href="/dashboard/buat" className="rv-btn-primary">
                                    <span>Buat Event</span>
                                    <span className="inline-flex h-5 w-5 items-center justify-center rounded-full bg-[#0C0C0F] text-[#FDFDFD]">
                                        <PillArrow />
                                    </span>
                                </Link>
                            ) : null}
                            {isOwner ? (
                                <Link href="/dashboard/organisasi" className="rv-btn-secondary">
                                    Kelola Organisasi
                                </Link>
                            ) : null}
                        </div>
                    </section>
                ) : (
                    <section className="grid grid-cols-1 gap-5 md:grid-cols-2 lg:grid-cols-3">
                        {events.map((event) => {
                            const badge = eventBadgeStyle(event.status, event.phase);
                            const pending = event.pending_payment_count ?? 0;
                            const registered = event.registered_count ?? 0;
                            const quota = event.total_quota ?? 0;
                            const isDraft = event.status === 'draf' || event.phase === 'draf';
                            const isArchived =
                                event.status === 'selesai' || event.phase === 'arsip';
                            const jenisLabel =
                                (event.jenis && JENIS_LABEL[event.jenis]) ?? event.jenis ?? 'Lomba';
                            const ctaHref = isDraft
                                ? `/dashboard/event/${event.id}/buat/1`
                                : `/dashboard/event/${event.id}`;
                            const ctaLabel = isDraft
                                ? 'Lanjutkan Draf'
                                : isArchived
                                  ? 'Lihat Arsip'
                                  : 'Kelola Event';

                            return (
                                <article
                                    key={event.id}
                                    className="flex flex-col justify-between rounded-[16px] border border-[#1E2024] bg-[#131417] p-6 transition-colors hover:border-[#2E313B]"
                                >
                                    <div>
                                        <div className="flex flex-wrap items-center justify-between gap-2">
                                            <span
                                                className={`inline-flex items-center rounded-full px-3 py-1 text-[12px] font-semibold ${badge.className}`}
                                            >
                                                {badge.label}
                                            </span>
                                            <span className="truncate font-[family-name:var(--font-mono)] text-[12px] text-[#AFB0B2]">
                                                {event.subdomain}.{portalBase}
                                            </span>
                                        </div>

                                        <h2 className="mt-5 font-[family-name:var(--font-display)] text-[30px] font-normal leading-[1.12] text-[#FEFFFF]">
                                            {event.judul}
                                        </h2>
                                        <p className="mt-2 text-[13px] text-[#AFB0B2]">
                                            {jenisLabel} &middot; {registered} / {quota} kuota
                                            &middot; {event.tanggal_selesai ?? 'Belum dijadwalkan'}
                                        </p>

                                        {pending > 0 ? (
                                            <div className="mt-5 rounded-[10px] bg-[#FBE180] px-3.5 py-2.5 text-[13px] font-semibold text-[#0C0C0F]">
                                                {pending} bukti bayar menunggu verifikasi panitia
                                            </div>
                                        ) : (
                                            <div className="mt-5 rounded-[10px] border border-[#262830] bg-[#090A0C] px-3.5 py-2.5 text-[13px] text-[#AFB0B2]">
                                                Tidak ada bukti bayar yang menunggu.
                                            </div>
                                        )}
                                    </div>

                                    <div className="mt-6">
                                        <Link href={ctaHref} className="rv-btn-primary">
                                            <span className="inline-flex h-5 w-5 items-center justify-center rounded-full bg-[#0C0C0F] text-[#FDFDFD]">
                                                <PillArrow />
                                            </span>
                                            <span>{ctaLabel}</span>
                                        </Link>
                                    </div>
                                </article>
                            );
                        })}
                    </section>
                )}

                <section className="mt-6 flex flex-col justify-between gap-4 rounded-[16px] border border-[#1E2024] bg-[#131417] px-6 py-5 sm:flex-row sm:items-center">
                    <div className="min-w-0">
                        <h2 className="text-[15px] font-semibold text-[#FEFFFF]">
                            Kepemilikan organisasi aktif
                        </h2>
                        <p className="mt-1 text-[13px] leading-relaxed text-[#AFB0B2]">
                            {formatRoleSummary(memberSummary)}
                        </p>
                    </div>
                    {isOwner ? (
                        <Link href="/dashboard/organisasi" className="rv-btn-secondary shrink-0 text-[13px]">
                            Atur Panitia &amp; Peran
                        </Link>
                    ) : null}
                </section>
            </DashboardLayout>
        </>
    );
}
