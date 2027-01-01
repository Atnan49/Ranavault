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
