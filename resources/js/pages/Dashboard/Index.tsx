import { Head, Link, usePage } from '@inertiajs/react';
import DashboardLayout from '../../layouts/DashboardLayout';
import type { SharedProps } from '../../types';

interface EventItem {
    id: number;
    judul: string;
    subdomain: string;
    status: string;
}

interface DashboardIndexProps {
    events: EventItem[];
    portalBase: string;
}

const EVENT_STATUS_LABEL: Record<string, string> = {
    draf: 'Draf',
    terbit: 'Terbit',
    selesai: 'Selesai',
    diblokir: 'Diblokir',
};

export default function DashboardIndex({ events, portalBase }: DashboardIndexProps) {
    const page = usePage<SharedProps>();
    const activeOrg = page.props.org?.active ?? null;
    const isOwner = activeOrg?.role === 'pemilik';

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
                {events.length === 0 ? (
                    <section className="rv-card px-6 py-12 text-center sm:px-10">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Belum ada event di organisasi ini
                        </h2>
                        <p className="mx-auto mt-2 max-w-[50ch] text-[15px] leading-relaxed text-[var(--ink-muted)]">
                            Pembuatan event 7 langkah akan dibuka pada Tahap 3. Untuk sekarang,
                            Anda dapat menyiapkan identitas organisasi dan mengundang anggota panitia.
                        </p>
                        {isOwner ? (
                            <div className="mt-6">
                                <Link href="/dashboard/organisasi" className="rv-btn-primary">
                                    Kelola organisasi
                                </Link>
                            </div>
                        ) : null}
                    </section>
                ) : (
                    <section className="rv-card overflow-x-auto">
                        <table className="w-full min-w-[520px] border-collapse text-left text-[14px]">
                            <thead>
                                <tr className="border-b border-[var(--line)] bg-[var(--bg-subtle)] text-[var(--ink-muted)]">
                                    <th className="px-5 py-3.5 font-medium">Nama event</th>
                                    <th className="px-5 py-3.5 font-medium">Alamat portal</th>
                                    <th className="px-5 py-3.5 font-medium">Status</th>
                                </tr>
                            </thead>
                            <tbody>
                                {events.map((event) => (
                                    <tr
                                        key={event.id}
                                        className="border-b border-[var(--line)] last:border-b-0"
                                    >
                                        <td className="px-5 py-4 font-medium text-[var(--ink)]">
                                            {event.judul}
                                        </td>
                                        <td className="px-5 py-4 text-[var(--ink-muted)]">
                                            {event.subdomain}.{portalBase}
                                        </td>
                                        <td className="px-5 py-4 text-[var(--ink)]">
                                            {EVENT_STATUS_LABEL[event.status] ?? event.status}
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </section>
                )}
            </DashboardLayout>
        </>
    );
}
