import { Head, router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import DashboardLayout from '../../layouts/DashboardLayout';

interface MemberRow {
    id: number;
    user_id: number;
    name: string;
    email: string;
    peran: string;
    peran_label: string;
}

interface InvitationRow {
    id: number;
    email: string;
    peran: string;
    peran_label: string;
    expires_at: string;
    is_expired: boolean;
}

interface LogRow {
    id: number;
    aksi: string;
    ringkasan: string;
    created_at: string;
}

interface OrganisasiProps {
    organization: {
        id: number;
        nama: string;
        slug: string;
        info_pembayaran: string | null;
    };
    brandKit: {
        nama_penyelenggara: string | null;
        warna_utama: string;
        font_pasangan: string;
    };
    members: MemberRow[];
    invitations: InvitationRow[];
    logs: LogRow[];
}

const ROLE_OPTIONS = [
    { value: 'pemilik', label: 'Pemilik' },
    { value: 'admin_event', label: 'Admin event' },
    { value: 'verifikator', label: 'Verifikator' },
    { value: 'petugas_check_in', label: 'Petugas check-in' },
];

function OrgProfileForm({
    organization,
}: {
    organization: OrganisasiProps['organization'];
}) {
    const profileForm = useForm({
        nama: organization.nama,
        slug: organization.slug,
        info_pembayaran: organization.info_pembayaran ?? '',
    });

    const submitProfile = (event: FormEvent) => {
        event.preventDefault();
        profileForm.put('/dashboard/organisasi/profil', { preserveScroll: true });
    };

    return (
        <form onSubmit={submitProfile} className="mt-5 max-w-xl space-y-4">
            <div>
                <label
                    htmlFor="org-nama"
                    className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                >
                    Nama organisasi
                </label>
                <input
                    id="org-nama"
                    type="text"
                    required
                    value={profileForm.data.nama}
                    onChange={(e) => profileForm.setData('nama', e.target.value)}
                    className="rv-input"
                />
                {profileForm.errors.nama ? (
                    <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                        {profileForm.errors.nama}
                    </p>
                ) : null}
            </div>

            <div>
                <label
                    htmlFor="org-slug"
                    className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                >
                    Slug
                </label>
                <input
                    id="org-slug"
                    type="text"
                    required
                    value={profileForm.data.slug}
                    onChange={(e) => profileForm.setData('slug', e.target.value)}
                    className="rv-input"
                />
                {profileForm.errors.slug ? (
                    <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                        {profileForm.errors.slug}
                    </p>
                ) : null}
            </div>

            <div>
                <label
                    htmlFor="org-pembayaran"
                    className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                >
                    Info rekening atau QRIS (opsional)
                </label>
                <textarea
                    id="org-pembayaran"
                    rows={3}
                    value={profileForm.data.info_pembayaran}
                    onChange={(e) => profileForm.setData('info_pembayaran', e.target.value)}
                    className="rv-input py-2.5"
                    placeholder="Bank, nomor rekening, dan nama penerima"
                />
                {profileForm.errors.info_pembayaran ? (
                    <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                        {profileForm.errors.info_pembayaran}
                    </p>
                ) : null}
            </div>

            <button type="submit" disabled={profileForm.processing} className="rv-btn-primary">
                {profileForm.processing ? 'Menyimpan...' : 'Simpan profil'}
            </button>
        </form>
    );
}

function BrandKitForm({ brandKit }: { brandKit: OrganisasiProps['brandKit'] }) {
    const brandForm = useForm({
        nama_penyelenggara: brandKit.nama_penyelenggara ?? '',
        warna_utama: brandKit.warna_utama,
        font_pasangan: brandKit.font_pasangan,
    });

    const submitBrand = (event: FormEvent) => {
        event.preventDefault();
        brandForm.put('/dashboard/organisasi/identitas', { preserveScroll: true });
    };

    return (
        <form onSubmit={submitBrand} className="mt-5 max-w-xl space-y-4">
            <div>
                <label
                    htmlFor="brand-penyelenggara"
                    className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                >
                    Nama penyelenggara di footer portal
                </label>
                <input
                    id="brand-penyelenggara"
                    type="text"
                    value={brandForm.data.nama_penyelenggara}
                    onChange={(e) => brandForm.setData('nama_penyelenggara', e.target.value)}
                    className="rv-input"
                />
                {brandForm.errors.nama_penyelenggara ? (
                    <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                        {brandForm.errors.nama_penyelenggara}
                    </p>
                ) : null}
            </div>

            <div className="grid gap-4 sm:grid-cols-2">
                <div>
                    <label
                        htmlFor="brand-color"
                        className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                    >
                        Warna utama (hex)
                    </label>
                    <input
                        id="brand-color"
                        type="text"
                        required
                        value={brandForm.data.warna_utama}
                        onChange={(e) => brandForm.setData('warna_utama', e.target.value)}
                        className="rv-input"
                        placeholder="#2F5BD8"
                    />
                    {brandForm.errors.warna_utama ? (
                        <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                            {brandForm.errors.warna_utama}
                        </p>
                    ) : null}
                </div>

                <div>
                    <label
                        htmlFor="brand-font"
                        className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                    >
                        Pasangan font
                    </label>
                    <select
                        id="brand-font"
                        value={brandForm.data.font_pasangan}
                        onChange={(e) => brandForm.setData('font_pasangan', e.target.value)}
                        className="rv-input"
                    >
                        <option value="inter">Inter</option>
                        <option value="geist">Geist</option>
                        <option value="instrument_serif">Instrument Serif</option>
                    </select>
                    {brandForm.errors.font_pasangan ? (
                        <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                            {brandForm.errors.font_pasangan}
                        </p>
                    ) : null}
                </div>
            </div>

            <button type="submit" disabled={brandForm.processing} className="rv-btn-primary">
                {brandForm.processing ? 'Menyimpan...' : 'Simpan identitas'}
            </button>
        </form>
    );
}

export default function DashboardOrganisasi({
    organization,
    brandKit,
    members,
    invitations,
    logs,
}: OrganisasiProps) {
    const [memberError, setMemberError] = useState<string | null>(null);
    const inviteForm = useForm({
        email: '',
        peran: 'admin_event',
    });

    const submitInvite = (event: FormEvent) => {
        event.preventDefault();
        inviteForm.post('/dashboard/organisasi/undangan', {
            preserveScroll: true,
            onSuccess: () => inviteForm.reset('email'),
        });
    };

    const changeRole = (memberId: number, peran: string) => {
        setMemberError(null);
        router.put(
            `/dashboard/organisasi/anggota/${memberId}/peran`,
            { peran },
            {
                preserveScroll: true,
                onError: (errors) => {
                    setMemberError(errors.peran ?? 'Perubahan peran tidak dapat diproses.');
                },
            },
        );
    };

    const removeMember = (member: MemberRow) => {
        if (!window.confirm(`Cabut ${member.name} (${member.email}) dari organisasi ini?`)) {
            return;
        }
        setMemberError(null);
        router.delete(`/dashboard/organisasi/anggota/${member.id}`, {
            preserveScroll: true,
            onError: () => {
                setMemberError('Anggota tidak dapat dicabut saat ini.');
            },
        });
    };

    const cancelInvitation = (inv: InvitationRow) => {
        if (!window.confirm(`Batalkan undangan untuk ${inv.email}?`)) {
            return;
        }
        router.delete(`/dashboard/organisasi/undangan/${inv.id}`, { preserveScroll: true });
    };

    return (
        <>
            <Head title="Organisasi · Ranavault" />
            <DashboardLayout
                title="Organisasi"
                description="Atur profil organisasi, identitas bawaan, anggota panitia, dan pantau catatan aktivitas."
            >
                <div className="space-y-8">
                    <section className="rv-card p-6 sm:p-8">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Profil organisasi
                        </h2>
                        <OrgProfileForm key={organization.id} organization={organization} />
                    </section>

                    <section className="rv-card p-6 sm:p-8">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Identitas bawaan
                        </h2>
                        <BrandKitForm key={organization.id} brandKit={brandKit} />
                    </section>

                    <section className="rv-card p-6 sm:p-8">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Panitia & undangan
                        </h2>

                        {memberError ? (
                            <div
                                role="alert"
                                className="mt-4 rounded-[var(--radius-control)] border border-[#F0B4AE] bg-[var(--danger-bg)] px-3.5 py-2.5 text-[14px] text-[var(--danger)]"
                            >
                                {memberError}
                            </div>
                        ) : null}

                        <form
                            onSubmit={submitInvite}
                            className="mt-5 grid gap-3 border-b border-[var(--line)] pb-6 sm:grid-cols-[1fr_200px_auto] sm:items-end"
                        >
                            <div>
                                <label
                                    htmlFor="invite-email"
                                    className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                                >
                                    Email anggota baru
                                </label>
                                <input
                                    id="invite-email"
                                    type="email"
                                    required
                                    value={inviteForm.data.email}
                                    onChange={(e) => inviteForm.setData('email', e.target.value)}
                                    className="rv-input"
                                    placeholder="panitia@organisasi.id"
                                />
                            </div>
                            <div>
                                <label
                                    htmlFor="invite-role"
                                    className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                                >
                                    Peran
                                </label>
                                <select
                                    id="invite-role"
                                    value={inviteForm.data.peran}
                                    onChange={(e) => inviteForm.setData('peran', e.target.value)}
                                    className="rv-input"
                                >
                                    {ROLE_OPTIONS.map((opt) => (
                                        <option key={opt.value} value={opt.value}>
                                            {opt.label}
                                        </option>
                                    ))}
                                </select>
                            </div>
                            <button
                                type="submit"
                                disabled={inviteForm.processing}
                                className="rv-btn-primary shrink-0"
                            >
                                {inviteForm.processing ? 'Mengirim...' : 'Kirim undangan'}
                            </button>
                        </form>

                        {inviteForm.errors.email ? (
                            <p className="mt-2 text-[13px] text-[var(--danger)]">
                                {inviteForm.errors.email}
                            </p>
                        ) : null}
                        {inviteForm.errors.peran ? (
                            <p className="mt-2 text-[13px] text-[var(--danger)]">
                                {inviteForm.errors.peran}
                            </p>
                        ) : null}

                        <div className="mt-6 overflow-x-auto">
                            <h3 className="mb-3 text-[14px] font-medium text-[var(--ink-muted)]">
                                Anggota aktif ({members.length})
                            </h3>
                            <table className="w-full min-w-[540px] border-collapse text-left text-[14px]">
                                <thead>
                                    <tr className="border-b border-[var(--line)] text-[var(--ink-muted)]">
                                        <th className="py-2.5 pr-4 font-medium">Nama</th>
                                        <th className="py-2.5 pr-4 font-medium">Email</th>
                                        <th className="py-2.5 pr-4 font-medium">Peran</th>
                                        <th className="py-2.5 text-right font-medium">Tindakan</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {members.map((member) => (
                                        <tr
                                            key={member.id}
                                            className="border-b border-[var(--line)] last:border-b-0"
                                        >
                                            <td className="py-3 pr-4 font-medium text-[var(--ink)]">
                                                {member.name}
                                            </td>
                                            <td className="py-3 pr-4 text-[var(--ink-muted)]">
                                                {member.email}
                                            </td>
                                            <td className="py-3 pr-4">
                                                <label className="sr-only" htmlFor={`role-${member.id}`}>
                                                    Peran untuk {member.name}
                                                </label>
                                                <select
                                                    id={`role-${member.id}`}
                                                    value={member.peran}
                                                    onChange={(e) =>
                                                        changeRole(member.id, e.target.value)
                                                    }
                                                    className="rv-input min-w-[160px] text-[14px]"
                                                >
                                                    {ROLE_OPTIONS.map((opt) => (
                                                        <option key={opt.value} value={opt.value}>
                                                            {opt.label}
                                                        </option>
                                                    ))}
                                                </select>
                                            </td>
                                            <td className="py-3 text-right">
                                                <button
                                                    type="button"
                                                    onClick={() => removeMember(member)}
                                                    className="rv-btn-danger"
                                                >
                                                    Cabut
                                                </button>
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>

                        {invitations.length > 0 ? (
                            <div className="mt-8 border-t border-[var(--line)] pt-6">
                                <h3 className="mb-3 text-[14px] font-medium text-[var(--ink-muted)]">
                                    Undangan terbuka ({invitations.length})
                                </h3>
                                <ul className="divide-y divide-[var(--line)]">
                                    {invitations.map((inv) => (
                                        <li
                                            key={inv.id}
                                            className="flex flex-col justify-between gap-3 py-3 sm:flex-row sm:items-center"
                                        >
                                            <div className="min-w-0">
                                                <p className="break-words text-[14px] font-medium text-[var(--ink)]">
                                                    {inv.email}
                                                </p>
                                                <p className="text-[13px] text-[var(--ink-muted)]">
                                                    Peran: {inv.peran_label} ·{' '}
                                                    {inv.is_expired ? (
                                                        <span className="font-medium text-[var(--danger)]">
                                                            Kedaluwarsa
                                                        </span>
                                                    ) : (
                                                        <span>Berlaku hingga {inv.expires_at}</span>
                                                    )}
                                                </p>
                                            </div>
                                            <button
                                                type="button"
                                                onClick={() => cancelInvitation(inv)}
                                                className="rv-btn-danger shrink-0"
                                            >
                                                Batalkan
                                            </button>
                                        </li>
                                    ))}
                                </ul>
                            </div>
                        ) : null}
                    </section>

                    <section className="rv-card p-6 sm:p-8">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Catatan aktivitas
                        </h2>
                        {logs.length === 0 ? (
                            <p className="mt-4 text-[14px] text-[var(--ink-muted)]">
                                Belum ada catatan aktivitas untuk organisasi ini.
                            </p>
                        ) : (
                            <ul className="mt-4 divide-y divide-[var(--line)]">
                                {logs.map((entry) => (
                                    <li
                                        key={entry.id}
                                        className="flex flex-col justify-between gap-1 py-3 text-[14px] sm:flex-row sm:items-center sm:gap-4"
                                    >
                                        <span className="min-w-0 break-words text-[var(--ink)]">
                                            {entry.ringkasan}
                                        </span>
                                        <span className="shrink-0 text-[13px] text-[var(--ink-muted)]">
                                            {entry.created_at}
                                        </span>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </section>
                </div>
            </DashboardLayout>
        </>
    );
}
