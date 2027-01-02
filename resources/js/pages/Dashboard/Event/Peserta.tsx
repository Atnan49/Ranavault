import { Head, Link, router } from '@inertiajs/react';
import { type FormEvent, useEffect, useState } from 'react';
import FigCraftEventShell from '../../../components/events/FigCraftEventShell';
import type { EventSummaryRecord } from '../../../layouts/EventLayout';
import type { ParticipantCounts, ParticipantListItem } from '../../../types';

interface PesertaPageProps {
    event: EventSummaryRecord;
    participants: ParticipantListItem[];
    categories: Array<{ id: number; nama: string }>;
    counts: ParticipantCounts;
    filters: {
        q: string;
        status: string;
        category_id: number | null;
    };
    pagination: {
        page: number;
        total_pages: number;
        total: number;
        per_page: number;
    };
    pendingVerificationCount: number;
    portalBase: string;
    portalScheme?: string;
}

function formatRupiah(amount: number): string {
    if (amount <= 0) return 'Gratis';
    return 'Rp' + amount.toLocaleString('id-ID');
}

function statusPill(status: string): { label: string; bg: string; fg: string } {
    switch (status) {
        case 'menunggu_verifikasi':
            return { label: 'Menunggu', bg: '#FBE180', fg: '#0C0C0F' };
        case 'lunas':
            return { label: 'Lunas', bg: '#A6E8CD', fg: '#0C0C0F' };
        case 'menunggu_bayar':
            return { label: 'Belum bayar', bg: '#DAC6F9', fg: '#0C0C0F' };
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

export default function Peserta({
    event,
    participants,
    categories,
    counts,
    filters,
    pagination,
    pendingVerificationCount,
    portalBase,
    portalScheme,
}: PesertaPageProps) {
    const [searchText, setSearchText] = useState(filters.q ?? '');

    useEffect(() => {
        setSearchText(filters.q ?? '');
    }, [filters.q]);

    const applyFilter = (next: { q?: string; status?: string; category_id?: string | number | null; page?: number }) => {
        const params: Record<string, string> = {};
        const qVal = (next.q ?? searchText).trim();
        const stVal = next.status ?? filters.status;
        const catVal = next.category_id === undefined ? filters.category_id : next.category_id;
        const pageVal = next.page ?? 1;

        if (qVal) params.q = qVal;
        if (stVal && stVal !== 'semua') params.status = stVal;
        if (catVal && Number(catVal) > 0) params.category_id = String(catVal);
        if (pageVal > 1) params.page = String(pageVal);

        router.get(`/dashboard/event/${event.id}/peserta`, params, {
            preserveState: true,
            replace: true,
        });
    };

    const handleSearchSubmit = (e: FormEvent) => {
        e.preventDefault();
        applyFilter({ q: searchText, page: 1 });
    };

    const statusTabs = [
        { key: 'semua', label: 'Semua', count: counts.semua },
        { key: 'menunggu_verifikasi', label: 'Menunggu', count: counts.menunggu_verifikasi },
        { key: 'lunas', label: 'Lunas', count: counts.lunas },
        { key: 'menunggu_bayar', label: 'Belum bayar', count: counts.menunggu_bayar },
        { key: 'ditolak', label: 'Ditolak', count: counts.ditolak },
        { key: 'arsip', label: 'Arsip', count: counts.arsip },
    ];

    return (
        <>
            <Head title={`Peserta | ${event.judul}`} />
            <FigCraftEventShell
                event={event}
                activeNav="peserta"
                pendingVerificationCount={pendingVerificationCount}
                portalBase={portalBase}
                portalScheme={portalScheme}
            >
                <div className="mb-6">
                    <h1
                        className="text-[36px] leading-tight font-normal tracking-[-0.01em] text-[#FEFFFF] sm:text-[42px]"
                        style={{ fontFamily: 'var(--font-display)' }}
                    >
                        Peserta
                    </h1>
                    <p className="mt-1 text-[15px] text-[#AFB0B2]">
                        Cari, saring, dan verifikasi semua pendaftaran di event ini.
                    </p>
                </div>

                <div className="mb-5 flex flex-col gap-3 lg:flex-row lg:items-center">
                    <form onSubmit={handleSearchSubmit} className="flex min-w-0 flex-1 gap-2">
                        <label htmlFor="peserta-search" className="sr-only">
                            Cari nama tim, peserta, atau nomor pendaftaran
                        </label>
                        <input
                            id="peserta-search"
                            type="search"
                            value={searchText}
                            onChange={(e) => setSearchText(e.target.value)}
                            placeholder="Cari nama tim, ketua, atau nomor pendaftaran"
                            className="min-h-[44px] w-full min-w-0 flex-1 rounded-full border border-[#262830] bg-[#131417] px-4 text-[16px] text-[#FEFFFF] placeholder:text-[#8E9299] focus-visible:outline-[#DAC6F9]"
                        />
                        <button
                            type="submit"
                            className="inline-flex min-h-[44px] shrink-0 items-center rounded-full border border-[#262830] bg-[#1A1B1D] px-4 text-[14px] font-medium text-[#FEFFFF] hover:border-[#3E414C] focus-visible:outline-[#DAC6F9]"
                        >
                            Cari
                        </button>
                    </form>

                    {categories.length > 1 ? (
                        <div className="shrink-0">
                            <label htmlFor="peserta-category" className="sr-only">
                                Saring kategori
                            </label>
                            <select
                                id="peserta-category"
                                value={filters.category_id ?? ''}
                                onChange={(e) => applyFilter({ category_id: e.target.value || null, page: 1 })}
                                className="min-h-[44px] w-full rounded-full border border-[#262830] bg-[#131417] px-4 text-[16px] text-[#FEFFFF] focus-visible:outline-[#DAC6F9] lg:w-auto"
                            >
                                <option value="">Semua cabang</option>
                                {categories.map((c) => (
                                    <option key={c.id} value={c.id}>
                                        {c.nama}
                                    </option>
                                ))}
                            </select>
                        </div>
                    ) : null}
                </div>

                <div className="mb-5 flex flex-wrap gap-2" role="group" aria-label="Filter status">
                    {statusTabs.map((tab) => {
                        const active = filters.status === tab.key;
                        return (
                            <button
                                key={tab.key}
                                type="button"
                                onClick={() => applyFilter({ status: tab.key, page: 1 })}
                                aria-pressed={active}
                                className={`inline-flex min-h-[44px] items-center gap-1.5 rounded-full px-4 text-[13px] font-medium transition-colors focus-visible:outline-[#DAC6F9] ${
                                    active
                                        ? 'bg-[#DAC6F9] text-[#0C0C0F]'
                                        : 'border border-[#262830] bg-[#131417] text-[#FEFFFF] hover:border-[#3E414C]'
                                }`}
                            >
                                <span>{tab.label}</span>
                                <span
                                    className="text-[12px] opacity-80"
                                    style={{ fontFamily: 'var(--font-mono)' }}
                                >
                                    {tab.count}
                                </span>
                            </button>
                        );
                    })}
                </div>

                <div className="overflow-hidden rounded-[14px] border border-[#1E2024] bg-[#131417]">
                    {participants.length === 0 ? (
                        <div className="px-6 py-14 text-center">
                            <p className="text-[16px] font-medium text-[#FEFFFF]">
                                Belum ada pendaftaran yang sesuai.
                            </p>
                            <p className="mt-1.5 text-[14px] text-[#AFB0B2]">
                                {filters.q || filters.status !== 'semua' || filters.category_id
                                    ? 'Coba ubah kata kunci pencarian atau pilih filter Semua.'
                                    : 'Pendaftaran peserta dari portal event akan muncul di halaman ini.'}
                            </p>
                        </div>
                    ) : (
                        <>
                            <div className="overflow-x-auto">
                                <table className="w-full min-w-[780px] border-collapse text-left text-[14px]">
                                    <thead>
                                        <tr className="border-b border-[#1E2024] text-[12px] font-medium text-[#AFB0B2]">
                                            <th className="px-5 py-3.5">Tim / Peserta</th>
                                            <th className="px-4 py-3.5">No. pendaftaran</th>
                                            <th className="px-4 py-3.5">Cabang</th>
                                            <th className="px-4 py-3.5">Anggota</th>
                                            <th className="px-4 py-3.5">Nominal</th>
                                            <th className="px-4 py-3.5">Masuk</th>
                                            <th className="px-4 py-3.5">Status</th>
                                            <th className="px-5 py-3.5 text-right">
                                                <span className="sr-only">Aksi</span>
                                            </th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {participants.map((row) => {
                                            const pill = statusPill(row.status);
                                            const isPending = row.status === 'menunggu_verifikasi';
                                            return (
                                                <tr
                                                    key={row.id}
                                                    className="border-b border-[#1E2024] last:border-b-0 hover:bg-[#1A1B1D]/60"
                                                >
                                                    <td className="px-5 py-4 font-medium text-[#FEFFFF]">
                                                        <div className="max-w-[220px] truncate">
                                                            {row.display_name}
                                                        </div>
                                                    </td>
                                                    <td
                                                        className="px-4 py-4 text-[13px] text-[#AFB0B2]"
                                                        style={{ fontFamily: 'var(--font-mono)' }}
                                                    >
                                                        {row.nomor_pendaftaran}
                                                    </td>
                                                    <td className="px-4 py-4 text-[#AFB0B2]">
                                                        {row.category_name}
                                                    </td>
                                                    <td
                                                        className="px-4 py-4 text-[#FEFFFF]"
                                                        style={{ fontFamily: 'var(--font-mono)' }}
                                                    >
                                                        {row.member_count}
                                                    </td>
                                                    <td
                                                        className="px-4 py-4 font-medium text-[#FEFFFF]"
                                                        style={{ fontFamily: 'var(--font-mono)' }}
                                                    >
                                                        {formatRupiah(row.total_amount)}
                                                    </td>
                                                    <td className="px-4 py-4 text-[13px] text-[#AFB0B2]">
                                                        {row.created_at_wib}
                                                    </td>
                                                    <td className="px-4 py-4">
                                                        <span
                                                            className="inline-flex items-center rounded-full px-3 py-1 text-[12px] font-semibold"
                                                            style={{
                                                                backgroundColor: pill.bg,
                                                                color: pill.fg,
                                                            }}
                                                        >
                                                            {pill.label}
                                                        </span>
                                                    </td>
                                                    <td className="px-5 py-4 text-right">
                                                        <Link
                                                            href={`/dashboard/event/${event.id}/peserta/${row.id}`}
                                                            className={`inline-flex min-h-[44px] items-center justify-center rounded-full px-5 text-[13px] font-semibold transition-colors focus-visible:outline-[#DAC6F9] ${
                                                                isPending
                                                                    ? 'bg-[#FDFDFD] text-[#0C0C0F] hover:bg-[#E7E7EA]'
                                                                    : 'border border-[#262830] bg-[#090A0C] text-[#FEFFFF] hover:border-[#3E414C]'
                                                            }`}
                                                        >
                                                            {isPending ? 'Periksa' : 'Lihat'}
                                                        </Link>
                                                    </td>
                                                </tr>
                                            );
                                        })}
                                    </tbody>
                                </table>
                            </div>

                            <div className="flex flex-col gap-3 border-t border-[#1E2024] px-5 py-4 sm:flex-row sm:items-center sm:justify-between">
                                <p className="text-[13px] text-[#AFB0B2]">
                                    Menampilkan {participants.length} dari {pagination.total} pendaftaran
                                    {pagination.total_pages > 1
                                        ? ` (halaman ${pagination.page} dari ${pagination.total_pages})`
                                        : ''}
                                </p>
                                <div className="flex gap-2">
                                    <button
                                        type="button"
                                        disabled={pagination.page <= 1}
                                        onClick={() => applyFilter({ page: pagination.page - 1 })}
                                        className="inline-flex min-h-[44px] items-center rounded-full border border-[#262830] bg-[#090A0C] px-4 text-[13px] font-medium text-[#FEFFFF] disabled:cursor-not-allowed disabled:opacity-40 focus-visible:outline-[#DAC6F9]"
                                    >
                                        Sebelumnya
                                    </button>
                                    <button
                                        type="button"
                                        disabled={pagination.page >= pagination.total_pages}
                                        onClick={() => applyFilter({ page: pagination.page + 1 })}
                                        className="inline-flex min-h-[44px] items-center rounded-full border border-[#262830] bg-[#090A0C] px-4 text-[13px] font-medium text-[#FEFFFF] disabled:cursor-not-allowed disabled:opacity-40 focus-visible:outline-[#DAC6F9]"
                                    >
                                        Berikutnya
                                    </button>
                                </div>
                            </div>
                        </>
                    )}
                </div>
            </FigCraftEventShell>
        </>
    );
}
