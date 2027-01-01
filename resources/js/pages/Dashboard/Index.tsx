import { Head, Link, usePage } from '@inertiajs/react';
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
}

interface DashboardIndexProps {
    events: EventItem[];
    portalBase: string;
    canManageEvents?: boolean;
}

const EVENT_STATUS_LABEL: Record<string, string> = {
    draf: 'Draf',
    terbit: 'Terbit',
    selesai: 'Selesai',
    diblokir: 'Diblokir',
};

const PHASE_LABEL: Record<string, string> = {
    draf: 'Draf',
    buka: 'Dibuka',
    tenggang: 'Masa tenggang',
    arsip: 'Arsip',
    diblokir: 'Diblokir',
};

const JENIS_LABEL: Record<string, string> = {
    lomba: 'Lomba',
    seminar: 'Seminar',
    komunitas: 'Komunitas',
};

export default function DashboardIndex({
    events,
    portalBase,
    canManageEvents = false,
}: DashboardIndexProps) {
    const page = usePage<SharedProps>();
    const activeOrg = page.props.org?.active ?? null;
    const isOwner = activeOrg?.role === 'pemilik';
    const canCreate = canManageEvents || activeOrg?.role === 'pemilik' || activeOrg?.role === 'admin_event';

    return (
        <>
            <Head title="Semua event · Ranavault" />
            <DashboardLayout
                title="Semua event"
                description={
                    activeOrg
                        ? `Daftar event milik ${activeOrg.nama} (peran Anda: ${activeOrg.role_label}).`
                        : 'Daftar event organisasi aktif Anda.'
                }
            >
                <div className="mb-5 flex flex-wrap items-center justify-between gap-3">
                    <p className="text-[14px] text-[var(--ink-muted)]">
                        {events.length === 0
                            ? 'Mulai dari membuat draf event pertama Anda.'
                            : `${events.length} event tercatat di organisasi ini.`}
                    </p>
                    {canCreate ? (
                        <Link href="/dashboard/buat" className="rv-btn-primary">
                            Buat event
                        </Link>
                    ) : null}
                </div>

                {events.length === 0 ? (
                    <section className="rv-card px-6 py-12 text-center sm:px-10">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Belum ada event di organisasi ini
                        </h2>
                        <p className="mx-auto mt-2 max-w-[52ch] text-[15px] leading-relaxed text-[var(--ink-muted)]">
                            Buat draf event melalui 7 langkah terpandu untuk menyiapkan subdomain,
                            tampilan portal, kategori peserta, dan formulir pendaftaran.
                        </p>
                        <div className="mt-6 flex flex-wrap justify-center gap-3">
                            {canCreate ? (
                                <Link href="/dashboard/buat" className="rv-btn-primary">
                                    Buat event
                                </Link>
                            ) : null}
                            {isOwner ? (
                                <Link href="/dashboard/organisasi" className="rv-btn-secondary">
                                    Kelola organisasi
                                </Link>
                            ) : null}
                        </div>
                    </section>
                ) : (
                    <section className="rv-card overflow-x-auto">
                        <table className="w-full min-w-[600px] border-collapse text-left text-[14px]">
                            <thead>
                                <tr className="border-b border-[var(--line)] bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
                                    <th className="px-5 py-3.5 font-medium">Nama event</th>
                                    <th className="px-5 py-3.5 font-medium">Jenis</th>
                                    <th className="px-5 py-3.5 font-medium">Alamat portal</th>
                                    <th className="px-5 py-3.5 font-medium">Status</th>
                                    <th className="px-5 py-3.5 font-medium">Jadwal selesai</th>
                                </tr>
                            </thead>
                            <tbody>
                                {events.map((event) => {
                                    const badgeText =
                                        (event.phase && PHASE_LABEL[event.phase]) ??
                                        EVENT_STATUS_LABEL[event.status] ??
                                        event.status;
                                    return (
                                        <tr
                                            key={event.id}
                                            className="border-b border-[var(--line)] last:border-b-0"
                                        >
                                            <td className="px-5 py-4 font-medium text-[var(--ink)]">
                                                <Link
                                                    href={`/dashboard/event/${event.id}`}
                                                    className="inline-flex min-h-[44px] items-center text-[var(--accent)] hover:underline"
                                                >
                                                    {event.judul}
                                                </Link>
                                            </td>
                                            <td className="px-5 py-4 text-[var(--ink-muted)]">
                                                {(event.jenis && JENIS_LABEL[event.jenis]) ??
                                                    event.jenis ??
                                                    'Lomba'}
                                            </td>
                                            <td className="px-5 py-4 text-[var(--ink-muted)]">
                                                {event.subdomain}.{portalBase}
                                            </td>
                                            <td className="px-5 py-4 text-[var(--ink)]">
                                                <span className="inline-block rounded-full border border-[var(--line)] bg-[var(--bg-subtle)] px-2.5 py-0.5 text-[12px] font-medium">
                                                    {badgeText}
                                                </span>
                                            </td>
                                            <td className="px-5 py-4 text-[var(--ink-muted)]">
                                                {event.tanggal_selesai ?? 'Belum diatur'}
                                            </td>
                                        </tr>
                                    );
                                })}
                            </tbody>
                        </table>
                    </section>
                )}
            </DashboardLayout>
        </>
    );
}
