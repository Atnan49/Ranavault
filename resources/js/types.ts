export interface AuthUser {
    id: number;
    name: string;
    email: string;
    verified: boolean;
    has_password: boolean;
}

export interface OrgSummary {
    id: number;
    nama: string;
    slug: string;
    role: 'pemilik' | 'admin_event' | 'verifikator' | 'petugas_check_in' | string;
    role_label: string;
}

export interface SharedProps {
    name?: string;
    status?: string | null;
    error?: string | null;
    auth?: {
        user: AuthUser | null;
    };
    org?: {
        active: OrgSummary;
        list: OrgSummary[];
    } | null;
    errors?: Record<string, string>;
    [key: string]: unknown;
}

export interface ParticipantListItem {
    id: number;
    nomor_pendaftaran: string;
    display_name: string;
    is_team: boolean;
    nama: string;
    email: string;
    category_name: string;
    member_count: number;
    total_amount: number;
    status: 'menunggu_bayar' | 'menunggu_verifikasi' | 'lunas' | 'ditolak' | 'kedaluwarsa' | 'dibatalkan' | string;
    created_at_wib: string;
}

export interface ParticipantCounts {
    semua: number;
    menunggu_verifikasi: number;
    lunas: number;
    menunggu_bayar: number;
    ditolak: number;
    arsip: number;
}

export interface TeamMemberRecord {
    id: number;
    nama: string;
    email: string;
    whatsapp: string;
    peran: 'ketua' | 'anggota' | string;
}

export interface AnswerRecord {
    id: number;
    label: string;
    jenis: string;
    value: string;
}

export interface PrivateFileRecord {
    id: number;
    label: string;
    original_name: string;
    mime_type: string;
    size_bytes: number;
}

export interface PaymentRecord {
    id: number;
    mime_type: string;
    metode: 'transfer_bank' | 'qris' | 'gratis' | string;
    jumlah: number;
    status: 'menunggu_verifikasi' | 'disetujui' | 'ditolak' | string;
    alasan_tolak: string | null;
    has_file: boolean;
    is_image: boolean;
    created_at_wib: string;
    diperiksa_pada_wib: string | null;
}

export interface HistoryRecord {
    id: number;
    aksi: string;
    ringkasan: string;
    created_at_wib: string;
}

export interface SubmissionRecord {
    id: number;
    judul: string;
    deskripsi: string | null;
    tautan_eksternal: string | null;
    has_file: boolean;
    original_name: string | null;
    mime_type: string | null;
    size_bytes: number;
    dikumpulkan_pada_wib: string | null;
    dikunci_pada_wib: string | null;
}
