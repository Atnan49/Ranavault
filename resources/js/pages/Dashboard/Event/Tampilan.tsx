import { Head, router, usePage } from '@inertiajs/react';
import { type ChangeEvent, useState } from 'react';
import MobilePortalPreview, {
    type GradientPresetOption,
    type SectionStyleEntry,
    type StudioDraftState,
} from '../../../components/events/MobilePortalPreview';
import EventLayout, {
    type CategoryRecord,
    type EventBrandingRecord,
    type EventSummaryRecord,
} from '../../../layouts/EventLayout';
import type { SharedProps } from '../../../types';

interface RevisionRecord {
    id: number;
    versi: number;
    created_at: string;
}

interface TampilanProps {
    event: EventSummaryRecord;
    branding: EventBrandingRecord & { active_revision: number; has_draft: boolean };
    workingDraft: StudioDraftState;
    revisions: RevisionRecord[];
    presets: GradientPresetOption[];
    categories: CategoryRecord[];
    portalBase: string;
    portalScheme?: string;
}

const SECTION_LABELS: Record<string, string> = {
    kategori: 'Kategori & biaya',
    linimasa: 'Linimasa',
    dokumen: 'Dokumen & panduan',
    pengumuman: 'Pengumuman',
    faq: 'Tanya jawab (FAQ)',
    kontak: 'Kontak panitia',
};

const DEFAULT_ORDER = ['kategori', 'linimasa', 'dokumen', 'pengumuman', 'faq', 'kontak'];

const ISTILAH_FIELDS: Array<{ key: string; label: string; placeholder: string }> = [
    { key: 'cta_label', label: 'Tombol utama', placeholder: 'Lihat kategori' },
    { key: 'kategori_label', label: 'Judul bagian kategori', placeholder: 'Kategori & biaya' },
    { key: 'linimasa_label', label: 'Judul bagian linimasa', placeholder: 'Linimasa' },
    { key: 'dokumen_label', label: 'Judul bagian dokumen', placeholder: 'Dokumen & panduan' },
    { key: 'pengumuman_label', label: 'Judul bagian pengumuman', placeholder: 'Pengumuman terbaru' },
    { key: 'faq_label', label: 'Judul bagian FAQ', placeholder: 'Tanya jawab' },
    { key: 'kontak_label', label: 'Judul bagian kontak', placeholder: 'Kontak panitia' },
];

function readXsrfToken(): string | null {
    const match = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]+)/);
    return match ? decodeURIComponent(match[1]) : null;
}

export default function EventTampilan({
    event,
    branding,
    workingDraft,
    revisions,
    presets,
    categories,
    portalBase,
    portalScheme,
}: TampilanProps) {
    const page = usePage<SharedProps>();
    const pageErrors = page.props.errors ?? {};
    const isReadOnly = event.status === 'selesai' || event.status === 'diblokir';

    const [gayaLinimasa, setGayaLinimasa] = useState<string>(workingDraft.gaya_linimasa ?? 'kartu');
    const [order, setOrder] = useState<string[]>(
        workingDraft.section_order_json && workingDraft.section_order_json.length > 0
            ? workingDraft.section_order_json
            : DEFAULT_ORDER,
    );
    const [styles, setStyles] = useState<Record<string, SectionStyleEntry>>(
        workingDraft.section_styles_json ?? {},
    );
    const [decorations, setDecorations] = useState<
        Record<string, Array<{ media_token: string; posisi: string; gerak: string }>>
    >(workingDraft.decorations_json ?? {});
    const [istilah, setIstilah] = useState<Record<string, string>>(workingDraft.istilah_json ?? {});
    const [busy, setBusy] = useState(false);
    const [notice, setNotice] = useState<string | null>(null);
    const [uploadErr, setUploadErr] = useState<string | null>(null);

    const draftPayload: StudioDraftState = {
        gaya_linimasa: gayaLinimasa,
        section_order_json: order,
        section_styles_json: styles,
        decorations_json: decorations,
        istilah_json: istilah,
    };

    const moveSection = (idx: number, dir: -1 | 1) => {
        const target = idx + dir;
        if (target < 0 || target >= order.length) return;
        const next = [...order];
        [next[idx], next[target]] = [next[target], next[idx]];
        setOrder(next);
    };

    const updateSectionStyle = (sec: string, patch: Partial<SectionStyleEntry>) => {
        setStyles((prev) => ({
            ...prev,
            [sec]: {
                tampil: prev[sec]?.tampil ?? true,
                mode: prev[sec]?.mode ?? 'default',
                ...prev[sec],
                ...patch,
            },
        }));
    };

    const uploadStudioImage = async (
        slot: string,
        file: File | null,
        onDone: (token: string) => void,
    ) => {
        if (!file) return;
        setUploadErr(null);
        setNotice(null);
        const body = new FormData();
        body.append('file', file);
        const xsrf = readXsrfToken();
        const headers: Record<string, string> = {
            Accept: 'application/json',
            'X-Requested-With': 'XMLHttpRequest',
        };
        if (xsrf) headers['X-XSRF-TOKEN'] = xsrf;
        try {
            const res = await fetch(`/dashboard/event/${event.id}/media/${slot}`, {
                method: 'POST',
                headers,
                body,
                credentials: 'same-origin',
            });
            const rawText = await res.text();
            let data: { public_token?: string; message?: string } = {};
            try {
                data = JSON.parse(rawText) as { public_token?: string; message?: string };
            } catch {
                // Non-JSON error response (e.g. 403/413 HTML body).
            }
            if (!res.ok || !data.public_token) {
                setUploadErr(
                    data.message ??
                        `Gagal mengunggah gambar (HTTP ${res.status}). Pastikan PNG/JPG/WebP maks. 2 MB.`,
                );
                return;
            }
            onDone(data.public_token);
            setNotice('Gambar diunggah ke draf. Klik Simpan draf lalu Terbitkan agar tampil di portal.');
        } catch {
            setUploadErr('Gagal mengunggah gambar studio.');
        }
    };

    const handleBgUpload = (sec: string, e: ChangeEvent<HTMLInputElement>) => {
        const file = e.target.files?.[0] ?? null;
        void uploadStudioImage(`bg_${sec}`, file, (token) => {
            updateSectionStyle(sec, { mode: 'image', media_token: token, scrim: Math.max(60, styles[sec]?.scrim ?? 65) });
        });
        e.target.value = '';
    };

    const handleDecoUpload = (sec: string, e: ChangeEvent<HTMLInputElement>) => {
        const file = e.target.files?.[0] ?? null;
        const current = decorations[sec] ?? [];
        if (current.length >= 2) {
            setUploadErr(`Maksimal 2 hiasan untuk bagian ${SECTION_LABELS[sec] ?? sec}.`);
            return;
        }
        const slotIdx = current.length + 1;
        void uploadStudioImage(`deco_${sec}_${slotIdx}`, file, (token) => {
            setDecorations((prev) => ({
                ...prev,
                [sec]: [
                    ...(prev[sec] ?? []),
                    { media_token: token, posisi: slotIdx === 1 ? 'kanan_atas' : 'kiri_bawah', gerak: 'diam' },
                ],
            }));
        });
        e.target.value = '';
    };

    const saveDraft = () => {
        setBusy(true);
        setNotice(null);
        router.put(
            `/dashboard/event/${event.id}/tampilan/draf`,
            draftPayload as unknown as Record<string, never>,
            {
                preserveScroll: true,
                onFinish: () => setBusy(false),
            },
        );
    };

    const publishStudio = () => {
        if (!window.confirm('Terbitkan draf tampilan ini ke portal publik?')) return;
        setBusy(true);
        router.put(
            `/dashboard/event/${event.id}/tampilan/draf`,
            draftPayload as unknown as Record<string, never>,
            {
                preserveScroll: true,
                onSuccess: () => {
                    router.post(`/dashboard/event/${event.id}/tampilan/terbitkan`, {}, {
                        preserveScroll: true,
                        onFinish: () => setBusy(false),
                    });
                },
                onError: () => setBusy(false),
            },
        );
    };

    const restoreRev = (rev: RevisionRecord) => {
        if (!window.confirm(`Muat revisi v${rev.versi} ke draf? Portal publik tidak berubah sampai Anda menekan Terbitkan.`)) {
            return;
        }
        router.post(
            `/dashboard/event/${event.id}/tampilan/kembalikan/${rev.id}`,
            {},
            { preserveScroll: false, preserveState: false },
        );
    };

    return (
        <>
            <Head title={`Tampilan · ${event.judul} · Ranavault`} />
            <EventLayout
                event={event}
                portalBase={portalBase}
                portalScheme={portalScheme}
                activeTab="tampilan"
            >
                <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_330px]">
                    <div className="space-y-6">
                        <section className="rv-card p-5 sm:p-6">
                            <div className="flex flex-wrap items-center justify-between gap-3">
                                <div>
                                    <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                                        Studio identitas portal
                                    </h2>
                                    <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                                        Revisi aktif: v{branding.active_revision}.{' '}
                                        {branding.has_draft
                                            ? 'Ada perubahan draf yang belum diterbitkan.'
                                            : 'Semua perubahan sudah terbit.'}
                                    </p>
                                </div>
                                {!isReadOnly ? (
                                    <div className="flex flex-wrap gap-2">
                                        <button
                                            type="button"
                                            disabled={busy}
                                            onClick={saveDraft}
                                            className="rv-btn-secondary"
                                        >
                                            Simpan draf
                                        </button>
                                        <button
                                            type="button"
                                            disabled={busy}
                                            onClick={publishStudio}
                                            className="rv-btn-primary"
                                        >
                                            Terbitkan tampilan
                                        </button>
                                    </div>
                                ) : null}
                            </div>

                            {notice ? (
                                <p className="mt-3 text-[13px] text-[var(--success)]">{notice}</p>
                            ) : null}
                            {uploadErr ? (
                                <p role="alert" className="mt-3 text-[13px] text-[var(--danger)]">
                                    {uploadErr}
                                </p>
                            ) : null}
                            {Object.keys(pageErrors).length > 0 ? (
                                <div
                                    role="alert"
                                    className="mt-3 rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318]"
                                >
                                    {Object.values(pageErrors).join(' ')}
                                </div>
                            ) : null}
                        </section>

                        <section className="rv-card p-5 sm:p-6">
                            <h3 className="text-[16px] font-semibold text-[var(--ink)]">
                                Gaya linimasa
                            </h3>
                            <div className="mt-3 grid gap-2 sm:grid-cols-3">
                                {[
                                    { value: 'kartu', label: 'Kartu bertumpuk' },
                                    { value: 'garis', label: 'Garis vertikal' },
                                    { value: 'jalur', label: 'Jalur mendatar' },
                                ].map((opt) => (
                                    <button
                                        key={opt.value}
                                        type="button"
                                        disabled={isReadOnly}
                                        aria-pressed={gayaLinimasa === opt.value}
                                        onClick={() => setGayaLinimasa(opt.value)}
                                        className={`min-h-[44px] rounded-[var(--radius-control)] border px-3 text-[14px] font-medium transition-colors ${
                                            gayaLinimasa === opt.value
                                                ? 'border-[var(--accent)] bg-[#EEF2FF] text-[var(--accent)]'
                                                : 'border-[var(--line)] bg-[var(--bg)] text-[var(--ink)] hover:bg-[var(--bg-subtle)]'
                                        }`}
                                    >
                                        {opt.label}
                                    </button>
                                ))}
                            </div>
                        </section>

                        <section className="rv-card p-5 sm:p-6">
                            <h3 className="text-[16px] font-semibold text-[var(--ink)]">
                                Urutan, latar, &amp; hiasan bagian
                            </h3>
                            <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
                                Maksimal 2 hiasan per bagian. Gambar latar diberi lapisan gelap otomatis agar teks tetap terbaca.
                            </p>
                            <div className="mt-4 space-y-4">
                                {order.map((sec, idx) => {
                                    const entry = styles[sec] ?? { tampil: true, mode: 'default' };
                                    const secDecos = decorations[sec] ?? [];
                                    return (
                                        <div
                                            key={sec}
                                            className="rounded-[var(--radius-card)] border border-[var(--line)] p-4"
                                        >
                                            <div className="flex flex-wrap items-center justify-between gap-2">
                                                <div className="flex items-center gap-3">
                                                    <input
                                                        id={`vis-${sec}`}
                                                        type="checkbox"
                                                        className="h-5 w-5"
                                                        disabled={isReadOnly}
                                                        checked={entry.tampil ?? true}
                                                        onChange={(e) =>
                                                            updateSectionStyle(sec, { tampil: e.target.checked })
                                                        }
                                                    />
                                                    <label
                                                        htmlFor={`vis-${sec}`}
                                                        className="text-[15px] font-medium text-[var(--ink)]"
                                                    >
                                                        {idx + 1}. {SECTION_LABELS[sec] ?? sec}
                                                    </label>
                                                </div>
                                                {!isReadOnly ? (
                                                    <div className="flex gap-2">
                                                        <button
                                                            type="button"
                                                            disabled={idx === 0}
                                                            onClick={() => moveSection(idx, -1)}
                                                            className="rv-btn-secondary text-[13px]"
                                                        >
                                                            Naik
                                                        </button>
                                                        <button
                                                            type="button"
                                                            disabled={idx === order.length - 1}
                                                            onClick={() => moveSection(idx, 1)}
                                                            className="rv-btn-secondary text-[13px]"
                                                        >
                                                            Turun
                                                        </button>
                                                    </div>
                                                ) : null}
                                            </div>

                                            <div className="mt-3 grid gap-3 sm:grid-cols-2">
                                                <div>
                                                    <label htmlFor={`bg-mode-${sec}`} className="rv-label">
                                                        Latar bagian
                                                    </label>
                                                    <select
                                                        id={`bg-mode-${sec}`}
                                                        disabled={isReadOnly}
                                                        value={entry.mode ?? 'default'}
                                                        onChange={(e) =>
                                                            updateSectionStyle(sec, {
                                                                mode: e.target.value as SectionStyleEntry['mode'],
                                                            })
                                                        }
                                                        className="rv-input"
                                                    >
                                                        <option value="default">Bawaan tema</option>
                                                        <option value="solid">Warna solid</option>
                                                        <option value="gradient">Gradien pilihan</option>
                                                        <option value="image">Gambar latar</option>
                                                    </select>
                                                </div>

                                                {entry.mode === 'solid' ? (
                                                    <div>
                                                        <label htmlFor={`bg-col-${sec}`} className="rv-label">
                                                            Warna hex
                                                        </label>
                                                        <input
                                                            id={`bg-col-${sec}`}
                                                            type="text"
                                                            maxLength={7}
                                                            disabled={isReadOnly}
                                                            value={entry.warna_latar ?? '#FFFFFF'}
                                                            onChange={(e) =>
                                                                updateSectionStyle(sec, { warna_latar: e.target.value })
                                                            }
                                                            className="rv-input"
                                                        />
                                                    </div>
                                                ) : null}

                                                {entry.mode === 'gradient' ? (
                                                    <div>
                                                        <label htmlFor={`bg-grad-${sec}`} className="rv-label">
                                                            Preset gradien
                                                        </label>
                                                        <select
                                                            id={`bg-grad-${sec}`}
                                                            disabled={isReadOnly}
                                                            value={entry.preset ?? presets[0]?.slug ?? 'senja'}
                                                            onChange={(e) =>
                                                                updateSectionStyle(sec, { preset: e.target.value })
                                                            }
                                                            className="rv-input"
                                                        >
                                                            {presets.map((p) => (
                                                                <option key={p.slug} value={p.slug}>
                                                                    {p.nama}
                                                                </option>
                                                            ))}
                                                        </select>
                                                    </div>
                                                ) : null}

                                                {entry.mode === 'image' ? (
                                                    <div className="space-y-2">
                                                        <label htmlFor={`bg-img-${sec}`} className="rv-label">
                                                            Unggah gambar latar (maks. 2 MB)
                                                        </label>
                                                        <input
                                                            id={`bg-img-${sec}`}
                                                            type="file"
                                                            accept="image/png,image/jpeg,image/webp"
                                                            disabled={isReadOnly}
                                                            onChange={(e) => handleBgUpload(sec, e)}
                                                            className="block min-h-[44px] w-full text-[13px]"
                                                        />
                                                        <label htmlFor={`bg-scrim-${sec}`} className="rv-label">
                                                            Kepekatan lapisan gelap ({entry.scrim ?? 65}%)
                                                        </label>
                                                        <input
                                                            id={`bg-scrim-${sec}`}
                                                            type="range"
                                                            min={60}
                                                            max={85}
                                                            disabled={isReadOnly}
                                                            value={Math.max(60, entry.scrim ?? 65)}
                                                            onChange={(e) =>
                                                                updateSectionStyle(sec, {
                                                                    scrim: Number(e.target.value),
                                                                })
                                                            }
                                                            className="w-full"
                                                        />
                                                    </div>
                                                ) : null}
                                            </div>

                                            <div className="mt-3 border-t border-[var(--line)] pt-3">
                                                <div className="flex flex-wrap items-center justify-between gap-2">
                                                    <span className="text-[13px] font-medium text-[var(--ink-muted)]">
                                                        Hiasan sudut ({secDecos.length}/2)
                                                    </span>
                                                    {!isReadOnly && secDecos.length < 2 ? (
                                                        <label className="rv-btn-secondary cursor-pointer text-[13px] focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-[var(--accent)]">
                                                            Tambah hiasan
                                                            <input
                                                                type="file"
                                                                accept="image/png,image/jpeg,image/webp"
                                                                className="sr-only"
                                                                onChange={(e) => handleDecoUpload(sec, e)}
                                                            />
                                                        </label>
                                                    ) : null}
                                                </div>
                                                {secDecos.length > 0 ? (
                                                    <div className="mt-2 space-y-2">
                                                        {secDecos.map((d, di) => (
                                                            <div
                                                                key={`${sec}-deco-${di}`}
                                                                className="flex flex-wrap items-center gap-2 text-[13px]"
                                                            >
                                                                <select
                                                                    aria-label={`Posisi hiasan ${di + 1} ${sec}`}
                                                                    disabled={isReadOnly}
                                                                    value={d.posisi}
                                                                    onChange={(e) => {
                                                                        const next = [...secDecos];
                                                                        next[di] = { ...d, posisi: e.target.value };
                                                                        setDecorations((prev) => ({
                                                                            ...prev,
                                                                            [sec]: next,
                                                                        }));
                                                                    }}
                                                                    className="rv-input w-auto"
                                                                >
                                                                    <option value="kiri_atas">Kiri atas</option>
                                                                    <option value="kanan_atas">Kanan atas</option>
                                                                    <option value="kiri_bawah">Kiri bawah</option>
                                                                    <option value="kanan_bawah">Kanan bawah</option>
                                                                </select>
                                                                <select
                                                                    aria-label={`Gerak hiasan ${di + 1} ${sec}`}
                                                                    disabled={isReadOnly}
                                                                    value={d.gerak}
                                                                    onChange={(e) => {
                                                                        const next = [...secDecos];
                                                                        next[di] = { ...d, gerak: e.target.value };
                                                                        setDecorations((prev) => ({
                                                                            ...prev,
                                                                            [sec]: next,
                                                                        }));
                                                                    }}
                                                                    className="rv-input w-auto"
                                                                >
                                                                    <option value="diam">Diam</option>
                                                                    <option value="lembut">Mengambang lembut</option>
                                                                </select>
                                                                {!isReadOnly ? (
                                                                    <button
                                                                        type="button"
                                                                        className="rv-btn-secondary text-[13px] text-[var(--danger)]"
                                                                        onClick={() =>
                                                                            setDecorations((prev) => ({
                                                                                ...prev,
                                                                                [sec]: secDecos.filter(
                                                                                    (_, idx2) => idx2 !== di,
                                                                                ),
                                                                            }))
                                                                        }
                                                                    >
                                                                        Hapus
                                                                    </button>
                                                                ) : null}
                                                            </div>
                                                        ))}
                                                    </div>
                                                ) : null}
                                            </div>
                                        </div>
                                    );
                                })}
                            </div>
                        </section>

                        <section className="rv-card p-5 sm:p-6">
                            <h3 className="text-[16px] font-semibold text-[var(--ink)]">
                                Istilah &amp; label portal
                            </h3>
                            <div className="mt-3 grid gap-3 sm:grid-cols-2">
                                {ISTILAH_FIELDS.map((item) => (
                                    <div key={item.key}>
                                        <label htmlFor={`ist-${item.key}`} className="rv-label">
                                            {item.label}
                                        </label>
                                        <input
                                            id={`ist-${item.key}`}
                                            type="text"
                                            maxLength={40}
                                            disabled={isReadOnly}
                                            value={istilah[item.key] ?? ''}
                                            placeholder={item.placeholder}
                                            onChange={(e) =>
                                                setIstilah((prev) => ({
                                                    ...prev,
                                                    [item.key]: e.target.value,
                                                }))
                                            }
                                            className="rv-input"
                                        />
                                    </div>
                                ))}
                            </div>
                        </section>

                        <section className="rv-card p-5 sm:p-6">
                            <h3 className="text-[16px] font-semibold text-[var(--ink)]">
                                Riwayat versi tampilan
                            </h3>
                            {revisions.length === 0 ? (
                                <p className="mt-2 text-[14px] text-[var(--ink-muted)]">
                                    Belum ada revisi yang diterbitkan.
                                </p>
                            ) : (
                                <ul className="mt-3 divide-y divide-[var(--line)]">
                                    {revisions.map((rev) => (
                                        <li
                                            key={rev.id}
                                            className="flex flex-wrap items-center justify-between gap-2 py-2.5 text-[14px]"
                                        >
                                            <span>
                                                <strong>v{rev.versi}</strong>{' '}
                                                <span className="text-[var(--ink-muted)]">
                                                    ({rev.created_at.slice(0, 16)})
                                                </span>
                                            </span>
                                            {!isReadOnly ? (
                                                <button
                                                    type="button"
                                                    onClick={() => restoreRev(rev)}
                                                    className="rv-btn-secondary text-[13px]"
                                                >
                                                    Pulihkan ke draf
                                                </button>
                                            ) : null}
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </section>
                    </div>

                    <MobilePortalPreview
                        judul={event.judul}
                        subdomain={event.subdomain}
                        portalBase={portalBase}
                        deskripsi={event.deskripsi_singkat}
                        jadwal={event.jadwal_teks}
                        lokasi={event.lokasi}
                        branding={branding}
                        categories={categories}
                        studio={draftPayload}
                        presets={presets}
                    />
                </div>
            </EventLayout>
        </>
    );
}
