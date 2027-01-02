import { Head, router, useForm } from '@inertiajs/react';
import { type FormEvent, useRef, useState } from 'react';
import EventLayout, {
    type AnnouncementRecord,
    type DocumentRecord,
    type EventSummaryRecord,
} from '../../../layouts/EventLayout';

interface KontenProps {
    event: EventSummaryRecord;
    documents: DocumentRecord[];
    announcements: AnnouncementRecord[];
    recipientCount: number;
    recipientCountUmum?: number;
    recipientCountPeserta?: number;
    portalBase: string;
    portalScheme?: string;
}

function formatBytes(bytes: number): string {
    if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    if (bytes >= 1024) return `${Math.ceil(bytes / 1024)} KB`;
    return `${bytes} B`;
}

export default function EventKonten({
    event,
    documents,
    announcements,
    recipientCount,
    recipientCountUmum,
    recipientCountPeserta,
    portalBase,
    portalScheme,
}: KontenProps) {
    const isTanpaAkun = event.mode_akses_peserta === 'tanpa_akun';
    const countUmum = recipientCountUmum ?? recipientCount;
    const countPeserta = recipientCountPeserta ?? recipientCount;
    const isReadOnly = event.status === 'selesai' || event.status === 'diblokir';
    const [editingAnnId, setEditingAnnId] = useState<number | null>(null);
    const fileInputRef = useRef<HTMLInputElement | null>(null);

    const docForm = useForm({
        judul: '',
        group_key: '',
        akses: 'umum',
        file: null as File | null,
    });

    const annForm = useForm({
        judul: '',
        isi: '',
        akses: 'umum',
        disematkan: false,
        kirim_email: false,
        terbitkan: true,
    });

    const existingGroups = Array.from(
        new Set(documents.filter((d) => !d.diarsipkan_pada).map((d) => d.group_key)),
    );

    const submitDoc = (e: FormEvent) => {
        e.preventDefault();
        docForm.post(`/dashboard/event/${event.id}/dokumen`, {
            forceFormData: true,
            preserveScroll: true,
            onSuccess: () => {
                docForm.reset();
                if (fileInputRef.current) fileInputRef.current.value = '';
            },
        });
    };

    const submitAnn = (e: FormEvent) => {
        e.preventDefault();
        if (editingAnnId) {
            annForm.put(`/dashboard/event/${event.id}/pengumuman/${editingAnnId}`, {
                preserveScroll: true,
                onSuccess: () => {
                    annForm.reset();
                    setEditingAnnId(null);
                },
            });
        } else {
            annForm.post(`/dashboard/event/${event.id}/pengumuman`, {
                preserveScroll: true,
                onSuccess: () => annForm.reset(),
            });
        }
    };

    const startEditAnn = (ann: AnnouncementRecord) => {
        setEditingAnnId(ann.id);
        annForm.clearErrors();
        annForm.setData({
            judul: ann.judul,
            isi: ann.isi,
            akses: ann.akses,
            disematkan: ann.disematkan,
            kirim_email: ann.kirim_email,
            terbitkan: Boolean(ann.diterbitkan_pada),
        });
    };

    const activeDocs = documents.filter((d) => !d.diarsipkan_pada);
    const activeAnns = announcements.filter((a) => !a.diarsipkan_pada);

    return (
        <>
            <Head title={`Konten · ${event.judul} · Ranavault`} />
            <EventLayout
                event={event}
                portalBase={portalBase}
                portalScheme={portalScheme}
                activeTab="konten"
            >
                <div className="space-y-6">
                    <section className="rv-card p-5 sm:p-6">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Dokumen &amp; panduan berversi
                        </h2>
                        <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                            Unggah PDF, PNG, JPG, atau WebP maksimal 10 MB. Gunakan kunci kelompok yang sama untuk menambahkan versi baru.
                        </p>

                        {!isReadOnly ? (
                            <form onSubmit={submitDoc} className="mt-4 grid gap-4 sm:grid-cols-2">
                                <div>
                                    <label htmlFor="doc-judul" className="rv-label">Judul dokumen</label>
                                    <input
                                        id="doc-judul"
                                        type="text"
                                        required
                                        maxLength={140}
                                        value={docForm.data.judul}
                                        onChange={(e) => docForm.setData('judul', e.target.value)}
                                        className="rv-input"
                                        placeholder="Contoh: Buku Panduan Lomba"
                                    />
                                </div>
                                <div>
                                    <label htmlFor="doc-group" className="rv-label">
                                        Kunci kelompok (opsional untuk versi baru)
                                    </label>
                                    <input
                                        id="doc-group"
                                        type="text"
                                        list="doc-groups"
                                        maxLength={80}
                                        value={docForm.data.group_key}
                                        onChange={(e) => docForm.setData('group_key', e.target.value)}
                                        className="rv-input"
                                        placeholder="Contoh: rulebook"
                                    />
                                    <datalist id="doc-groups">
                                        {existingGroups.map((g) => (
                                            <option key={g} value={g} />
                                        ))}
                                    </datalist>
                                </div>
                                <div>
                                    <label htmlFor="doc-akses" className="rv-label">Akses dokumen</label>
                                    <select
                                        id="doc-akses"
                                        value={docForm.data.akses}
                                        onChange={(e) => docForm.setData('akses', e.target.value)}
                                        className="rv-input text-[16px]"
                                    >
                                        <option value="umum">Umum (tampil di portal)</option>
                                        <option value="peserta">Khusus peserta (privat)</option>
                                    </select>
                                    {isTanpaAkun && docForm.data.akses === 'peserta' ? (
                                        <p className="mt-1 text-[12px] text-[var(--ink-muted)]">
                                            Dokumen khusus peserta hanya dapat diunduh jika mode akses peserta diatur ke Dengan akun.
                                        </p>
                                    ) : null}
                                </div>
                                <div>
                                    <label htmlFor="doc-file" className="rv-label">Berkas (maks. 10 MB)</label>
                                    <input
                                        ref={fileInputRef}
                                        id="doc-file"
                                        type="file"
                                        required
                                        accept=".pdf,image/png,image/jpeg,image/webp"
                                        onChange={(e) =>
                                            docForm.setData('file', e.target.files?.[0] ?? null)
                                        }
                                        className="block min-h-[44px] w-full text-[14px]"
                                    />
                                </div>
                                {Object.keys(docForm.errors).length > 0 ? (
                                    <div
                                        role="alert"
                                        className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318] sm:col-span-2"
                                    >
                                        {Object.values(docForm.errors).join(' ')}
                                    </div>
                                ) : null}
                                <div className="flex justify-end sm:col-span-2">
                                    <button type="submit" disabled={docForm.processing} className="rv-btn-primary">
                                        Unggah dokumen
                                    </button>
                                </div>
                            </form>
                        ) : null}

                        <div className="mt-6 overflow-x-auto border-t border-[var(--line)] pt-4">
                            {activeDocs.length === 0 ? (
                                <p className="text-[14px] text-[var(--ink-muted)]">
                                    Belum ada dokumen aktif.
                                </p>
                            ) : (
                                <table className="w-full min-w-[540px] border-collapse text-left text-[14px]">
                                    <thead>
                                        <tr className="text-[var(--ink-muted)]">
                                            <th className="py-2 font-medium">Dokumen</th>
                                            <th className="py-2 font-medium">Kelompok</th>
                                            <th className="py-2 font-medium">Versi</th>
                                            <th className="py-2 font-medium">Akses</th>
                                            <th className="py-2 font-medium">Ukuran</th>
                                            <th className="py-2 font-medium">Aksi</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {activeDocs.map((doc) => (
                                            <tr key={doc.id} className="border-t border-[var(--line)]">
                                                <td className="py-2.5 font-medium">{doc.judul}</td>
                                                <td className="py-2.5 text-[var(--ink-muted)]">{doc.group_key}</td>
                                                <td className="py-2.5">v{doc.versi}</td>
                                                <td className="py-2.5">
                                                    {doc.akses === 'umum' ? 'Umum' : 'Khusus peserta'}
                                                </td>
                                                <td className="py-2.5 text-[var(--ink-muted)]">
                                                    {formatBytes(doc.size_bytes)}
                                                </td>
                                                <td className="py-2.5">
                                                    <div className="flex flex-wrap gap-2">
                                                        <a
                                                            href={`/dashboard/event/${event.id}/dokumen/${doc.id}/unduh`}
                                                            className="rv-btn-secondary text-[13px]"
                                                        >
                                                            Unduh
                                                        </a>
                                                        {!isReadOnly ? (
                                                            <button
                                                                type="button"
                                                                className="rv-btn-secondary text-[13px] text-[var(--danger)]"
                                                                onClick={() => {
                                                                    if (window.confirm(`Arsipkan "${doc.judul}" v${doc.versi}?`)) {
                                                                        router.post(
                                                                            `/dashboard/event/${event.id}/dokumen/${doc.id}/arsipkan`,
                                                                            {},
                                                                            { preserveScroll: true },
                                                                        );
                                                                    }
                                                                }}
                                                            >
                                                                Arsipkan
                                                            </button>
                                                        ) : null}
                                                    </div>
                                                </td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            )}
                        </div>
                    </section>

                    <section className="rv-card p-5 sm:p-6">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Pengumuman resmi
                        </h2>
                        <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                            {annForm.data.akses === 'peserta'
                                ? `Pengumuman khusus peserta akan dikirim ke ${countPeserta} email peserta berstatus lunas.`
                                : `Saat ini ada ${countUmum} email peserta aktif yang dapat menerima pemberitahuan umum.`}
                        </p>
                        {isTanpaAkun && annForm.data.akses === 'peserta' ? (
                            <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
                                Catatan: tab pengumuman khusus peserta di dashboard peserta hanya aktif jika mode akses event adalah Dengan akun.
                            </p>
                        ) : null}

                        {!isReadOnly ? (
                            <form onSubmit={submitAnn} className="mt-4 grid gap-4 sm:grid-cols-2">
                                <div className="sm:col-span-2">
                                    <label htmlFor="ann-judul" className="rv-label">Judul pengumuman</label>
                                    <input
                                        id="ann-judul"
                                        type="text"
                                        required
                                        maxLength={140}
                                        value={annForm.data.judul}
                                        onChange={(e) => annForm.setData('judul', e.target.value)}
                                        className="rv-input"
                                    />
                                </div>
                                <div className="sm:col-span-2">
                                    <label htmlFor="ann-isi" className="rv-label">Isi pengumuman</label>
                                    <textarea
                                        id="ann-isi"
                                        rows={4}
                                        required
                                        maxLength={5000}
                                        value={annForm.data.isi}
                                        onChange={(e) => annForm.setData('isi', e.target.value)}
                                        className="rv-input"
                                    />
                                </div>
                                <div>
                                    <label htmlFor="ann-akses" className="rv-label">Akses</label>
                                    <select
                                        id="ann-akses"
                                        value={annForm.data.akses}
                                        onChange={(e) => annForm.setData('akses', e.target.value)}
                                        className="rv-input"
                                    >
                                        <option value="umum">Umum (tampil di portal)</option>
                                        <option value="peserta">Khusus peserta</option>
                                    </select>
                                </div>
                                <div className="flex flex-col justify-end gap-2">
                                    <label className="flex items-center gap-2 text-[14px]">
                                        <input
                                            type="checkbox"
                                            className="h-5 w-5"
                                            checked={annForm.data.disematkan}
                                            onChange={(e) => annForm.setData('disematkan', e.target.checked)}
                                        />
                                        Sematkan di atas
                                    </label>
                                    <label className="flex items-center gap-2 text-[14px]">
                                        <input
                                            type="checkbox"
                                            className="h-5 w-5"
                                            checked={annForm.data.terbitkan}
                                            onChange={(e) => annForm.setData('terbitkan', e.target.checked)}
                                        />
                                        Terbitkan sekarang
                                    </label>
                                </div>
                                {Object.keys(annForm.errors).length > 0 ? (
                                    <div
                                        role="alert"
                                        className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318] sm:col-span-2"
                                    >
                                        {Object.values(annForm.errors).join(' ')}
                                    </div>
                                ) : null}
                                <div className="flex justify-end gap-2 sm:col-span-2">
                                    {editingAnnId ? (
                                        <button
                                            type="button"
                                            className="rv-btn-secondary"
                                            onClick={() => {
                                                setEditingAnnId(null);
                                                annForm.reset();
                                            }}
                                        >
                                            Batal
                                        </button>
                                    ) : null}
                                    <button type="submit" disabled={annForm.processing} className="rv-btn-primary">
                                        {editingAnnId ? 'Simpan pengumuman' : 'Buat pengumuman'}
                                    </button>
                                </div>
                            </form>
                        ) : null}

                        <div className="mt-6 space-y-3 border-t border-[var(--line)] pt-4">
                            {activeAnns.length === 0 ? (
                                <p className="text-[14px] text-[var(--ink-muted)]">
                                    Belum ada pengumuman aktif.
                                </p>
                            ) : (
                                activeAnns.map((ann) => (
                                    <article
                                        key={ann.id}
                                        className="rounded-[var(--radius-card)] border border-[var(--line)] p-4"
                                    >
                                        <div className="flex flex-wrap items-start justify-between gap-2">
                                            <div>
                                                <h3 className="text-[16px] font-semibold text-[var(--ink)]">
                                                    {ann.judul}{' '}
                                                    {ann.disematkan ? (
                                                        <span className="ml-1 rounded-full bg-[#EEF2FF] px-2 py-0.5 text-[11px] font-medium text-[var(--accent)]">
                                                            Disematkan
                                                        </span>
                                                    ) : null}
                                                </h3>
                                                <p className="mt-0.5 text-[13px] text-[var(--ink-muted)]">
                                                    {ann.akses === 'umum' ? 'Umum' : 'Khusus peserta'} |{' '}
                                                    {ann.diterbitkan_pada ? 'Terbit' : 'Draf'}
                                                    {ann.email_dikirim_pada ? ' | Email sudah diantrekan' : ''}
                                                </p>
                                            </div>
                                            {!isReadOnly ? (
                                                <div className="flex flex-wrap gap-2">
                                                    <button
                                                        type="button"
                                                        className="rv-btn-secondary text-[13px]"
                                                        onClick={() => startEditAnn(ann)}
                                                    >
                                                        Ubah
                                                    </button>
                                                    {ann.diterbitkan_pada && !ann.email_dikirim_pada ? (
                                                        <button
                                                            type="button"
                                                            disabled={recipientCount === 0}
                                                            className="rv-btn-secondary text-[13px] disabled:cursor-not-allowed disabled:opacity-50"
                                                            title={
                                                                recipientCount === 0
                                                                    ? 'Belum ada peserta aktif untuk menerima email.'
                                                                    : undefined
                                                            }
                                                            onClick={() => {
                                                                if (
                                                                    recipientCount > 0 &&
                                                                    window.confirm(
                                                                        `Kirim pengumuman "${ann.judul}" ke ${recipientCount} penerima aktif? Tindakan ini hanya dapat dilakukan satu kali.`,
                                                                    )
                                                                ) {
                                                                    router.post(
                                                                        `/dashboard/event/${event.id}/pengumuman/${ann.id}/kirim-email`,
                                                                        {},
                                                                        { preserveScroll: true },
                                                                    );
                                                                }
                                                            }}
                                                        >
                                                            Kirim email ({recipientCount})
                                                        </button>
                                                    ) : null}
                                                    <button
                                                        type="button"
                                                        className="rv-btn-secondary text-[13px] text-[var(--danger)]"
                                                        onClick={() => {
                                                            if (window.confirm(`Arsipkan pengumuman "${ann.judul}"?`)) {
                                                                router.post(
                                                                    `/dashboard/event/${event.id}/pengumuman/${ann.id}/arsipkan`,
                                                                    {},
                                                                    { preserveScroll: true },
                                                                );
                                                            }
                                                        }}
                                                    >
                                                        Arsipkan
                                                    </button>
                                                </div>
                                            ) : null}
                                        </div>
                                        <p className="mt-2 whitespace-pre-line text-[14px] text-[var(--ink)]">
                                            {ann.isi}
                                        </p>
                                    </article>
                                ))
                            )}
                        </div>
                    </section>
                </div>
            </EventLayout>
        </>
    );
}
