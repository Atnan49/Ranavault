import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import type { SharedProps } from '../types';
import DashboardLayout from './DashboardLayout';

export interface EventSummaryRecord {
    id: number;
    organization_id?: number;
    subdomain: string;
    judul: string;
    status: string;
    phase: string;
    jenis: string;
    deskripsi_singkat?: string | null;
    jadwal_teks?: string | null;
    lokasi?: string | null;
    tanggal_mulai?: string | null;
    tanggal_selesai?: string | null;
    original_end_date?: string | null;
    grace_days?: number;
    mode_akses_peserta?: string;
    subdomain_terpilih?: boolean;
    bank_nama?: string | null;
    rekening_nomor?: string | null;
    rekening_atas_nama?: string | null;
    info_pembayaran?: string | null;
    batas_bayar_jam?: number;
    published_at?: string | null;
}

export interface EventBrandingRecord {
    template_slug: string;
    nama_penyelenggara: string | null;
    warna_utama: string;
    font_pasangan: string;
    logo_token: string | null;
    poster_token: string | null;
}

export interface PriceWaveRecord {
    id: number;
    nama: string;
    harga: number;
    mulai_pada: string;
    berakhir_pada: string;
}

export interface CategoryRecord {
    id: number;
    nama: string;
    slug: string | null;
    jenis: string;
    anggota_min: number;
    anggota_maks: number;
    deskripsi?: string | null;
    harga: number;
    kuota: number;
    terisi: number;
    buka_pada?: string | null;
    tutup_pada?: string | null;
    tenggat_karya?: string | null;
    bobot_penilaian?: Array<{ kriteria: string; persen: number }> | null;
    tautan_grup_wa?: string | null;
    image_token?: string | null;
    diarsipkan_pada: string | null;
    waves: PriceWaveRecord[];
}

export interface DocumentRecord {
    id: number;
    group_key: string;
    judul: string;
    versi: number;
    akses: 'umum' | 'peserta' | string;
    diarsipkan_pada: string | null;
    mime_type: string | null;
    size_bytes: number;
    original_name: string | null;
    public_token?: string | null;
    updated_at: string;
}

export interface AnnouncementRecord {
    id: number;
    judul: string;
    isi: string;
    akses: 'umum' | 'peserta' | string;
    disematkan: boolean;
    kirim_email: boolean;
    diterbitkan_pada: string | null;
    email_dikirim_pada: string | null;
    diarsipkan_pada: string | null;
    updated_at: string;
}

export interface FormFieldRecord {
    id: number;
    label: string;
    jenis: string;
    wajib: boolean;
    opsi_json: string[];
    urutan: number;
    is_system: boolean;
    diarsipkan_pada: string | null;
}

export interface EventSectionRecord {
    jenis: 'linimasa' | 'faq' | 'kontak' | string;
    isi_json: unknown;
    urutan: number;
    tampil: boolean;
}

export interface TemplateRecord {
    slug: string;
    nama: string;
    jenis: string;
    config_json: Record<string, unknown>;
}

export interface EventPayload {
    event: EventSummaryRecord | null;
    branding: EventBrandingRecord;
    qrisToken: string | null;
    sections: EventSectionRecord[];
    templates: TemplateRecord[];
    categories: CategoryRecord[];
    formFields: FormFieldRecord[];
    documents?: DocumentRecord[];
    portalBase: string;
    portalScheme?: string;
}

interface EventLayoutProps {
    event: EventSummaryRecord;
    portalBase: string;
    portalScheme?: string;
    activeTab: 'ringkasan' | 'peserta' | 'wizard' | 'tampilan' | 'kategori' | 'form' | 'konten' | 'pengaturan';
    pendingVerificationCount?: number;
    description?: string;
    children: ReactNode;
}

export default function EventLayout({
    event,
    portalBase,
    portalScheme,
    activeTab,
    pendingVerificationCount,
    description,
    children,
}: EventLayoutProps) {
    const page = usePage<SharedProps>();
    const activeOrg = page.props.org?.active ?? null;
    const errorFlash = page.props.error ?? null;
    const canManage = activeOrg?.role === 'pemilik' || activeOrg?.role === 'admin_event';
    const canReviewParticipants =
        canManage || activeOrg?.role === 'verifikator';

    const tabs = [
        { key: 'ringkasan', label: 'Ringkasan', href: `/dashboard/event/${event.id}`, show: true, badge: 0 },
        {
            key: 'peserta',
            label: 'Peserta',
            href: `/dashboard/event/${event.id}/peserta`,
            show: canReviewParticipants,
            badge: pendingVerificationCount ?? 0,
        },
        {
            key: 'wizard',
            label: 'Wizard',
            href: `/dashboard/event/${event.id}/buat/1`,
            show: canManage,
            badge: 0,
        },
        {
            key: 'tampilan',
            label: 'Tampilan',
            href: `/dashboard/event/${event.id}/tampilan`,
            show: canManage,
            badge: 0,
        },
        {
            key: 'kategori',
            label: 'Kategori',
            href: `/dashboard/event/${event.id}/kategori`,
            show: canManage,
            badge: 0,
        },
        { key: 'form', label: 'Form', href: `/dashboard/event/${event.id}/form`, show: canManage, badge: 0 },
        {
            key: 'konten',
            label: 'Konten',
            href: `/dashboard/event/${event.id}/konten`,
            show: canManage,
            badge: 0,
        },
        {
            key: 'pengaturan',
            label: 'Pengaturan',
            href: `/dashboard/event/${event.id}/pengaturan`,
            show: canManage,
            badge: 0,
        },
    ].filter((t) => t.show);

    const isLive = event.status === 'terbit' || event.status === 'selesai';
    const scheme = portalScheme === 'http' ? 'http' : 'https';
    const portalUrl = `${scheme}://${event.subdomain}.${portalBase}`;

    return (
        <DashboardLayout
            title={event.judul}
            description={description ?? `Portal: ${event.subdomain}.${portalBase}`}
        >
            {errorFlash ? (
                <div
                    role="alert"
                    className="mb-5 rounded-[var(--radius-card)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[14px] text-[#B42318]"
                >
                    {errorFlash}
                </div>
            ) : null}

            <div className="mb-6 flex flex-col gap-3 border-b border-[var(--line)] pb-4 sm:flex-row sm:items-center sm:justify-between">
                <nav
                    aria-label="Navigasi event"
                    className="flex flex-wrap items-center gap-1"
                >
                    {tabs.map((tab) => {
                        const active = tab.key === activeTab;
                        return (
                            <Link
                                key={tab.key}
                                href={tab.href}
                                aria-current={active ? 'page' : undefined}
                                className={`inline-flex min-h-[44px] items-center rounded-[var(--radius-control)] px-3 text-[14px] font-medium transition-colors ${
                                    active
                                        ? 'bg-[var(--bg)] text-[var(--ink)] ring-1 ring-[var(--line)]'
                                        : 'text-[var(--ink-muted)] hover:bg-[var(--bg)] hover:text-[var(--ink)]'
                                }`}
                            >
                                {tab.label}
                                {tab.badge > 0 ? (
                                    <span className="ml-2 inline-flex min-w-[20px] items-center justify-center rounded-full bg-[#FBE180] px-1.5 py-0.5 text-[11px] font-semibold text-[#0C0C0F]">
                                        {tab.badge}
                                    </span>
                                ) : null}
                            </Link>
                        );
                    })}
                </nav>

                <div className="flex flex-wrap items-center gap-2">
                    <Link href="/dashboard" className="rv-btn-secondary text-[14px]">
                        Semua event
                    </Link>
                    {isLive ? (
                        <a
                            href={portalUrl}
                            target="_blank"
                            rel="noreferrer"
                            className="rv-btn-primary text-[14px]"
                        >
                            Buka portal
                        </a>
                    ) : null}
                </div>
            </div>

            {children}
        </DashboardLayout>
    );
}
