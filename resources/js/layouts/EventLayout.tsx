import { type ReactNode } from 'react';
import FigCraftEventShell from '../components/events/FigCraftEventShell';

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
    return (
        <FigCraftEventShell
            event={event}
            activeNav={activeTab}
            pendingVerificationCount={pendingVerificationCount}
            portalBase={portalBase}
            portalScheme={portalScheme}
        >
            <div className="mb-7">
                <h1 className="font-[family-name:var(--font-display)] text-[34px] font-normal leading-[1.08] tracking-[-0.015em] text-[#FEFFFF] sm:text-[42px]">
                    {event.judul}
                </h1>
                <p className="mt-1.5 font-[family-name:var(--font-mono)] text-[13px] text-[#AFB0B2]">
                    {description ?? `${event.subdomain}.${portalBase}`}
                </p>
            </div>

            {children}
        </FigCraftEventShell>
    );
}
