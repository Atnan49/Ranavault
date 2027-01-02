import { Head, router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EventLayout, {
    type CategoryRecord,
    type EventSummaryRecord,
    type PriceWaveRecord,
} from '../../../layouts/EventLayout';

interface KategoriProps {
    event: EventSummaryRecord;
    categories: CategoryRecord[];
    portalBase: string;
    portalScheme?: string;
}

function toLocalDatetimeValue(raw?: string | null): string {
    if (!raw) return '';
    const d = new Date(raw);
    if (Number.isNaN(d.getTime())) return '';
    const wib = new Date(d.getTime() + 7 * 60 * 60 * 1000);
    return wib.toISOString().slice(0, 16);
}

export default function EventKategori({
    event,
    categories,
    portalBase,
    portalScheme,
}: KategoriProps) {
    const isReadOnly = event.status === 'selesai' || event.status === 'diblokir';
    const [waveCatId, setWaveCatId] = useState<number | null>(null);
    const [editWaveTarget, setEditWaveTarget] = useState<{
        catId: number;
        waveId: number;
    } | null>(null);
    const [editCatId, setEditCatId] = useState<number | null>(null);
    const [bobotRows, setBobotRows] = useState<Array<{ kriteria: string; persen: number }>>([]);
    const [uploadMsg, setUploadMsg] = useState<string | null>(null);
    const [uploadErr, setUploadErr] = useState<string | null>(null);

    const catForm = useForm({
        nama: '',
        jenis: 'perorangan',
        anggota_min: 1,
        anggota_maks: 1,
        deskripsi: '',
        harga: 0,
        kuota: 50,
    });

    const editCatForm = useForm({
        nama: '',
        jenis: 'perorangan',
        anggota_min: 1,
        anggota_maks: 1,
        deskripsi: '',
        harga: 0,
        kuota: 50,
        buka_pada: '',
        tutup_pada: '',
        tenggat_karya: '',
        tautan_grup_wa: '',
        bobot_penilaian: [] as Array<{ kriteria: string; persen: number }>,
    });

    const waveForm = useForm({
        nama: '',
        harga: 0,
        mulai_pada: '',
        berakhir_pada: '',
    });

    const submitCategory = (e: FormEvent) => {
        e.preventDefault();
        catForm.post(`/dashboard/event/${event.id}/kategori`, {
            preserveScroll: true,
            onSuccess: () => catForm.reset(),
        });
    };

    const startEditCategory = (cat: CategoryRecord) => {
        setEditCatId(cat.id);
        setWaveCatId(null);
        setEditWaveTarget(null);
        editCatForm.clearErrors();
        const rows = Array.isArray(cat.bobot_penilaian) ? cat.bobot_penilaian : [];
        setBobotRows(rows);
        editCatForm.setData({
            nama: cat.nama,
            jenis: cat.jenis,
            anggota_min: cat.anggota_min,
            anggota_maks: cat.anggota_maks,
            deskripsi: cat.deskripsi ?? '',
            harga: cat.harga,
            kuota: cat.kuota,
            buka_pada: toLocalDatetimeValue(cat.buka_pada),
            tutup_pada: toLocalDatetimeValue(cat.tutup_pada),
            tenggat_karya: toLocalDatetimeValue(cat.tenggat_karya),
            tautan_grup_wa: cat.tautan_grup_wa ?? '',
            bobot_penilaian: rows,
        });
    };

    const submitEditCategory = (e: FormEvent, catId: number) => {
        e.preventDefault();
        const cleanedBobot = bobotRows
            .map((r) => ({ kriteria: r.kriteria.trim(), persen: Number(r.persen) || 0 }))
            .filter((r) => r.kriteria.length > 0);
        editCatForm.transform((data) => ({ ...data, bobot_penilaian: cleanedBobot }));
        editCatForm.put(`/dashboard/event/${event.id}/kategori/${catId}`, {
            preserveScroll: true,
            onSuccess: () => setEditCatId(null),
        });
    };

    const handleMascotUpload = (catId: number, file: File | null) => {
        if (!file) return;
        setUploadMsg(null);
        setUploadErr(null);
        router.post(
            `/dashboard/event/${event.id}/kategori/${catId}/gambar`,
            { file },
            {
                forceFormData: true,
                preserveScroll: true,
                onSuccess: () => setUploadMsg('Gambar kategori berhasil diunggah.'),
                onError: (errors) =>
                    setUploadErr(
                        errors.file ?? 'Gagal mengunggah gambar (PNG/JPG/WebP maks. 2 MB).',
                    ),
            },
        );
    };

    const startEditWave = (catId: number, wave: PriceWaveRecord) => {
        setEditWaveTarget({ catId, waveId: wave.id });
        setWaveCatId(catId);
        setEditCatId(null);
        waveForm.clearErrors();
        waveForm.setData({
            nama: wave.nama,
            harga: wave.harga,
            mulai_pada: toLocalDatetimeValue(wave.mulai_pada),
            berakhir_pada: toLocalDatetimeValue(wave.berakhir_pada),
        });
    };

    const submitWave = (e: FormEvent, catId: number) => {
        e.preventDefault();
        if (editWaveTarget && editWaveTarget.catId === catId) {
            waveForm.put(
                `/dashboard/event/${event.id}/kategori/${catId}/gelombang/${editWaveTarget.waveId}`,
                {
                    preserveScroll: true,
                    onSuccess: () => {
                        waveForm.reset();
                        setWaveCatId(null);
                        setEditWaveTarget(null);
                    },
                },
            );
        } else {
            waveForm.post(`/dashboard/event/${event.id}/kategori/${catId}/gelombang`, {
                preserveScroll: true,
                onSuccess: () => {
                    waveForm.reset();
                    setWaveCatId(null);
                },
            });
        }
    };

    const handleArchive = (cat: CategoryRecord) => {
        if (!window.confirm(`Arsipkan kategori "${cat.nama}"? Kategori tidak lagi menerima pendaftar baru.`)) {
            return;
        }
        router.post(`/dashboard/event/${event.id}/kategori/${cat.id}/arsipkan`, {}, { preserveScroll: true });
    };

    const handleDelete = (cat: CategoryRecord) => {
        if (!window.confirm(`Hapus permanen kategori "${cat.nama}"?`)) return;
        router.delete(`/dashboard/event/${event.id}/kategori/${cat.id}`, { preserveScroll: true });
    };

    return (
        <>
            <Head title={`Kategori · ${event.judul} · Ranavault`} />
            <EventLayout
                event={event}
                portalBase={portalBase}
                portalScheme={portalScheme}
                activeTab="kategori"
            >
                {!isReadOnly ? (
                    <section className="rv-card p-5 sm:p-8">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Tambah kategori baru
                        </h2>
                        <form onSubmit={submitCategory} className="mt-4 grid gap-4 sm:grid-cols-2">
                            <div className="sm:col-span-2">
                                <label htmlFor="cat-nama" className="rv-label">Nama kategori</label>
                                <input
                                    id="cat-nama"
                                    type="text"
                                    required
                                    maxLength={100}
                                    value={catForm.data.nama}
                                    onChange={(e) => catForm.setData('nama', e.target.value)}
                                    className="rv-input"
                                    placeholder="Contoh: UI/UX Challenge"
                                />
                                {catForm.errors.nama ? (
                                    <p className="mt-1 text-[13px] text-[var(--danger)]">{catForm.errors.nama}</p>
                                ) : null}
                            </div>

                            <div>
                                <label htmlFor="cat-jenis" className="rv-label">Format peserta</label>
                                <select
                                    id="cat-jenis"
                                    value={catForm.data.jenis}
                                    onChange={(e) => {
                                        const val = e.target.value;
                                        catForm.setData({
                                            ...catForm.data,
                                            jenis: val,
                                            anggota_min: val === 'tim' ? 2 : 1,
                                            anggota_maks: val === 'tim' ? 3 : 1,
                                        });
                                    }}
                                    className="rv-input"
                                >
                                    <option value="perorangan">Perorangan</option>
                                    <option value="tim">Tim</option>
                                </select>
                            </div>

                            <div className="grid grid-cols-2 gap-3">
                                <div>
                                    <label htmlFor="cat-min" className="rv-label">Anggota min.</label>
                                    <input
                                        id="cat-min"
                                        type="number"
                                        min={1}
                                        max={20}
                                        disabled={catForm.data.jenis === 'perorangan'}
                                        value={catForm.data.anggota_min}
                                        onChange={(e) => catForm.setData('anggota_min', Number(e.target.value))}
                                        className="rv-input"
                                    />
                                </div>
                                <div>
                                    <label htmlFor="cat-max" className="rv-label">Anggota maks.</label>
                                    <input
                                        id="cat-max"
                                        type="number"
                                        min={1}
                                        max={20}
                                        disabled={catForm.data.jenis === 'perorangan'}
                                        value={catForm.data.anggota_maks}
                                        onChange={(e) => catForm.setData('anggota_maks', Number(e.target.value))}
                                        className="rv-input"
                                    />
                                </div>
                            </div>

                            <div>
                                <label htmlFor="cat-harga" className="rv-label">Harga dasar (Rp)</label>
                                <input
                                    id="cat-harga"
                                    type="number"
                                    min={0}
                                    value={catForm.data.harga}
                                    onChange={(e) => catForm.setData('harga', Number(e.target.value))}
                                    className="rv-input"
                                />
                            </div>

                            <div>
                                <label htmlFor="cat-kuota" className="rv-label">Kuota</label>
                                <input
                                    id="cat-kuota"
                                    type="number"
                                    min={1}
                                    value={catForm.data.kuota}
                                    onChange={(e) => catForm.setData('kuota', Number(e.target.value))}
                                    className="rv-input"
                                />
                            </div>

                            <div className="sm:col-span-2">
                                <label htmlFor="cat-desc" className="rv-label">Deskripsi (opsional)</label>
                                <textarea
                                    id="cat-desc"
                                    rows={2}
                                    maxLength={1000}
                                    value={catForm.data.deskripsi}
                                    onChange={(e) => catForm.setData('deskripsi', e.target.value)}
                                    className="rv-input"
                                />
                            </div>

                            {Object.keys(catForm.errors).length > 0 ? (
                                <div
                                    role="alert"
                                    className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318] sm:col-span-2"
                                >
                                    {Object.values(catForm.errors).join(' ')}
                                </div>
                            ) : null}

                            <div className="flex justify-end sm:col-span-2">
                                <button type="submit" disabled={catForm.processing} className="rv-btn-primary">
                                    Tambah kategori
                                </button>
                            </div>
                        </form>
                    </section>
                ) : null}

                {uploadMsg ? <p className="mt-4 text-[13px] text-[var(--success)]">{uploadMsg}</p> : null}
                {uploadErr ? (
                    <p role="alert" className="mt-4 text-[13px] text-[var(--danger)]">{uploadErr}</p>
                ) : null}

                <section className="mt-6 space-y-4">
                    {categories.length === 0 ? (
                        <div className="rv-card p-8 text-center text-[14px] text-[var(--ink-muted)]">
                            Belum ada kategori pada event ini.
                        </div>
                    ) : (
                        categories.map((cat) => (
                            <article key={cat.id} className="rv-card p-5 sm:p-6">
                                <div className="flex flex-wrap items-start justify-between gap-3">
                                    <div className="flex items-start gap-3">
                                        {cat.image_token ? (
                                            <img
                                                src={`/media/${cat.image_token}`}
                                                alt={cat.nama}
                                                className="h-12 w-12 shrink-0 rounded-[8px] border border-[var(--line)] object-cover"
                                            />
                                        ) : null}
                                        <div>
                                            <h3 className="text-[17px] font-semibold text-[var(--ink)]">
                                                {cat.nama}{' '}
                                                {cat.diarsipkan_pada ? (
                                                    <span className="ml-2 rounded-full border border-[var(--line)] bg-[var(--bg-subtle)] px-2 py-0.5 text-[12px] font-normal text-[var(--ink-muted)]">
                                                        Diarsipkan
                                                    </span>
                                                ) : null}
                                            </h3>
                                            <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                                                {cat.jenis === 'tim'
                                                    ? `Tim ${cat.anggota_min} sampai ${cat.anggota_maks} orang`
                                                    : 'Perorangan'}{' '}
                                                | Harga dasar: Rp{cat.harga.toLocaleString('id-ID')} | Terisi: {cat.terisi} / {cat.kuota}
                                            </p>
                                        </div>
                                    </div>
                                    {!isReadOnly ? (
                                        <div className="flex flex-wrap gap-2">
                                            {!cat.diarsipkan_pada ? (
                                                <button
                                                    type="button"
                                                    onClick={() =>
                                                        editCatId === cat.id
                                                            ? setEditCatId(null)
                                                            : startEditCategory(cat)
                                                    }
                                                    className="rv-btn-secondary text-[14px]"
                                                >
                                                    {editCatId === cat.id ? 'Tutup edit' : 'Ubah'}
                                                </button>
                                            ) : null}
                                            <button
                                                type="button"
                                                onClick={() => {
                                                    setEditWaveTarget(null);
                                                    waveForm.reset();
                                                    setWaveCatId(waveCatId === cat.id && !editWaveTarget ? null : cat.id);
                                                }}
                                                className="rv-btn-secondary text-[14px]"
                                            >
                                                Tambah gelombang
                                            </button>
                                            {!cat.diarsipkan_pada ? (
                                                <button
                                                    type="button"
                                                    onClick={() => handleArchive(cat)}
                                                    className="rv-btn-secondary text-[14px]"
                                                >
                                                    Arsipkan
                                                </button>
                                            ) : null}
                                            <button
                                                type="button"
                                                onClick={() => handleDelete(cat)}
                                                className="rv-btn-secondary text-[14px] text-[var(--danger)]"
                                            >
                                                Hapus
                                            </button>
                                        </div>
                                    ) : null}
                                </div>

                                {editCatId === cat.id && !isReadOnly ? (
                                    <form
                                        onSubmit={(e) => submitEditCategory(e, cat.id)}
                                        className="mt-4 grid gap-3 border-t border-[var(--line)] pt-4 sm:grid-cols-2"
                                    >
                                        <div className="sm:col-span-2">
                                            <label htmlFor={`ec-nama-${cat.id}`} className="rv-label">Nama kategori</label>
                                            <input
                                                id={`ec-nama-${cat.id}`}
                                                type="text"
                                                required
                                                maxLength={100}
                                                value={editCatForm.data.nama}
                                                onChange={(e) => editCatForm.setData('nama', e.target.value)}
                                                className="rv-input"
                                            />
                                        </div>
                                        <div>
                                            <label htmlFor={`ec-harga-${cat.id}`} className="rv-label">Harga dasar (Rp)</label>
                                            <input
                                                id={`ec-harga-${cat.id}`}
                                                type="number"
                                                min={0}
                                                value={editCatForm.data.harga}
                                                onChange={(e) => editCatForm.setData('harga', Number(e.target.value))}
                                                className="rv-input"
                                            />
                                        </div>
                                        <div>
                                            <label htmlFor={`ec-kuota-${cat.id}`} className="rv-label">Kuota</label>
                                            <input
                                                id={`ec-kuota-${cat.id}`}
                                                type="number"
                                                min={1}
                                                value={editCatForm.data.kuota}
                                                onChange={(e) => editCatForm.setData('kuota', Number(e.target.value))}
                                                className="rv-input"
                                            />
                                        </div>
                                        <div>
                                            <label htmlFor={`ec-buka-${cat.id}`} className="rv-label">Buka pendaftaran (WIB)</label>
                                            <input
                                                id={`ec-buka-${cat.id}`}
                                                type="datetime-local"
                                                value={editCatForm.data.buka_pada}
                                                onChange={(e) => editCatForm.setData('buka_pada', e.target.value)}
                                                className="rv-input"
                                            />
                                        </div>
                                        <div>
                                            <label htmlFor={`ec-tutup-${cat.id}`} className="rv-label">Tutup pendaftaran (WIB)</label>
                                            <input
                                                id={`ec-tutup-${cat.id}`}
                                                type="datetime-local"
                                                value={editCatForm.data.tutup_pada}
                                                onChange={(e) => editCatForm.setData('tutup_pada', e.target.value)}
                                                className="rv-input"
                                            />
                                        </div>
                                        <div>
                                            <label htmlFor={`ec-karya-${cat.id}`} className="rv-label">Tenggat karya (WIB)</label>
                                            <input
                                                id={`ec-karya-${cat.id}`}
                                                type="datetime-local"
                                                value={editCatForm.data.tenggat_karya}
                                                onChange={(e) => editCatForm.setData('tenggat_karya', e.target.value)}
                                                className="rv-input"
                                            />
                                            {event.mode_akses_peserta === 'tanpa_akun' ? (
                                                <p className="mt-1 text-[12px] text-[var(--ink-muted)]">
                                                    Catatan: pengumpulan karya hanya aktif jika mode akses peserta diatur ke Dengan akun.
                                                </p>
                                            ) : null}
                                        </div>
                                        <div>
                                            <label htmlFor={`ec-wa-${cat.id}`} className="rv-label">Tautan grup WhatsApp (opsional)</label>
                                            <input
                                                id={`ec-wa-${cat.id}`}
                                                type="url"
                                                maxLength={512}
                                                placeholder="https://chat.whatsapp.com/..."
                                                value={editCatForm.data.tautan_grup_wa}
                                                onChange={(e) => editCatForm.setData('tautan_grup_wa', e.target.value)}
                                                className="rv-input text-[16px]"
                                            />
                                        </div>
                                        <div>
                                            <label htmlFor={`ec-img-${cat.id}`} className="rv-label">Maskot / gambar kategori (maks. 2 MB)</label>
                                            <input
                                                id={`ec-img-${cat.id}`}
                                                type="file"
                                                accept="image/png,image/jpeg,image/webp"
                                                onChange={(e) => handleMascotUpload(cat.id, e.target.files?.[0] ?? null)}
                                                className="block min-h-[44px] w-full text-[13px]"
                                            />
                                        </div>
                                        <div className="sm:col-span-2">
                                            <label htmlFor={`ec-desc-${cat.id}`} className="rv-label">Deskripsi</label>
                                            <textarea
                                                id={`ec-desc-${cat.id}`}
                                                rows={2}
                                                maxLength={1000}
                                                value={editCatForm.data.deskripsi}
                                                onChange={(e) => editCatForm.setData('deskripsi', e.target.value)}
                                                className="rv-input"
                                            />
                                        </div>
                                        <div className="space-y-2 sm:col-span-2">
                                            <span className="rv-label">Bobot penilaian (opsional)</span>
                                            {bobotRows.map((row, ri) => (
                                                <div key={ri} className="grid grid-cols-[minmax(0,1fr)_90px_auto] gap-2">
                                                    <input
                                                        type="text"
                                                        aria-label={`Kriteria ${ri + 1}`}
                                                        value={row.kriteria}
                                                        placeholder="Kreativitas"
                                                        onChange={(e) => {
                                                            const next = [...bobotRows];
                                                            next[ri] = { ...row, kriteria: e.target.value };
                                                            setBobotRows(next);
                                                        }}
                                                        className="rv-input"
                                                    />
                                                    <input
                                                        type="number"
                                                        aria-label={`Persen kriteria ${ri + 1}`}
                                                        min={0}
                                                        max={100}
                                                        value={row.persen}
                                                        onChange={(e) => {
                                                            const next = [...bobotRows];
                                                            next[ri] = { ...row, persen: Number(e.target.value) };
                                                            setBobotRows(next);
                                                        }}
                                                        className="rv-input"
                                                    />
                                                    <button
                                                        type="button"
                                                        className="rv-btn-secondary text-[13px]"
                                                        onClick={() =>
                                                            setBobotRows(bobotRows.filter((_, i) => i !== ri))
                                                        }
                                                    >
                                                        Hapus
                                                    </button>
                                                </div>
                                            ))}
                                            <button
                                                type="button"
                                                className="rv-btn-secondary text-[13px]"
                                                onClick={() =>
                                                    setBobotRows([...bobotRows, { kriteria: '', persen: 0 }])
                                                }
                                            >
                                                Tambah kriteria penilaian
                                            </button>
                                        </div>
                                        {Object.keys(editCatForm.errors).length > 0 ? (
                                            <div
                                                role="alert"
                                                className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318] sm:col-span-2"
                                            >
                                                {Object.values(editCatForm.errors).join(' ')}
                                            </div>
                                        ) : null}
                                        <div className="flex justify-end gap-2 sm:col-span-2">
                                            <button
                                                type="button"
                                                onClick={() => setEditCatId(null)}
                                                className="rv-btn-secondary"
                                            >
                                                Batal
                                            </button>
                                            <button
                                                type="submit"
                                                disabled={editCatForm.processing}
                                                className="rv-btn-primary"
                                            >
                                                Simpan kategori
                                            </button>
                                        </div>
                                    </form>
                                ) : null}

                                {cat.waves.length > 0 ? (
                                    <div className="mt-4 overflow-x-auto border-t border-[var(--line)] pt-3">
                                        <table className="w-full min-w-[460px] border-collapse text-left text-[13px]">
                                            <thead>
                                                <tr className="text-[var(--ink-muted)]">
                                                    <th className="py-1.5 font-medium">Gelombang</th>
                                                    <th className="py-1.5 font-medium">Harga</th>
                                                    <th className="py-1.5 font-medium">Mulai (UTC)</th>
                                                    <th className="py-1.5 font-medium">Berakhir (UTC)</th>
                                                    <th className="py-1.5 font-medium">Aksi</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {cat.waves.map((w) => (
                                                    <tr key={w.id} className="border-t border-[var(--line)]">
                                                        <td className="py-2 font-medium">{w.nama}</td>
                                                        <td className="py-2">Rp{w.harga.toLocaleString('id-ID')}</td>
                                                        <td className="py-2 text-[var(--ink-muted)]">{w.mulai_pada}</td>
                                                        <td className="py-2 text-[var(--ink-muted)]">{w.berakhir_pada}</td>
                                                        <td className="py-2">
                                                            {!isReadOnly ? (
                                                                <div className="flex gap-3">
                                                                    <button
                                                                        type="button"
                                                                        className="inline-flex min-h-[44px] items-center text-[var(--accent)] hover:underline"
                                                                        onClick={() => startEditWave(cat.id, w)}
                                                                    >
                                                                        Ubah
                                                                    </button>
                                                                    <button
                                                                        type="button"
                                                                        className="inline-flex min-h-[44px] items-center text-[var(--danger)] hover:underline"
                                                                        onClick={() => {
                                                                            if (window.confirm(`Hapus gelombang "${w.nama}"?`)) {
                                                                                router.delete(
                                                                                    `/dashboard/event/${event.id}/kategori/${cat.id}/gelombang/${w.id}`,
                                                                                    { preserveScroll: true },
                                                                                );
                                                                            }
                                                                        }}
                                                                    >
                                                                        Hapus
                                                                    </button>
                                                                </div>
                                                            ) : null}
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                ) : null}

                                {waveCatId === cat.id && !isReadOnly ? (
                                    <form
                                        onSubmit={(e) => submitWave(e, cat.id)}
                                        className="mt-4 grid gap-3 border-t border-[var(--line)] pt-4 sm:grid-cols-2"
                                    >
                                        <div>
                                            <label htmlFor={`w-nama-${cat.id}`} className="rv-label">Nama gelombang</label>
                                            <input
                                                id={`w-nama-${cat.id}`}
                                                type="text"
                                                required
                                                maxLength={80}
                                                value={waveForm.data.nama}
                                                onChange={(e) => waveForm.setData('nama', e.target.value)}
                                                className="rv-input"
                                                placeholder="Early Bird"
                                            />
                                        </div>
                                        <div>
                                            <label htmlFor={`w-harga-${cat.id}`} className="rv-label">Harga (Rp)</label>
                                            <input
                                                id={`w-harga-${cat.id}`}
                                                type="number"
                                                min={0}
                                                required
                                                value={waveForm.data.harga}
                                                onChange={(e) => waveForm.setData('harga', Number(e.target.value))}
                                                className="rv-input"
                                            />
                                        </div>
                                        <div>
                                            <label htmlFor={`w-start-${cat.id}`} className="rv-label">Mulai (WIB)</label>
                                            <input
                                                id={`w-start-${cat.id}`}
                                                type="datetime-local"
                                                required
                                                value={waveForm.data.mulai_pada}
                                                onChange={(e) => waveForm.setData('mulai_pada', e.target.value)}
                                                className="rv-input"
                                            />
                                        </div>
                                        <div>
                                            <label htmlFor={`w-end-${cat.id}`} className="rv-label">Berakhir (WIB)</label>
                                            <input
                                                id={`w-end-${cat.id}`}
                                                type="datetime-local"
                                                required
                                                value={waveForm.data.berakhir_pada}
                                                onChange={(e) => waveForm.setData('berakhir_pada', e.target.value)}
                                                className="rv-input"
                                            />
                                        </div>
                                        {Object.keys(waveForm.errors).length > 0 ? (
                                            <div
                                                role="alert"
                                                className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318] sm:col-span-2"
                                            >
                                                {Object.values(waveForm.errors).join(' ')}
                                            </div>
                                        ) : null}
                                        <div className="flex justify-end gap-2 sm:col-span-2">
                                            <button
                                                type="button"
                                                onClick={() => {
                                                    setWaveCatId(null);
                                                    setEditWaveTarget(null);
                                                }}
                                                className="rv-btn-secondary"
                                            >
                                                Batal
                                            </button>
                                            <button type="submit" disabled={waveForm.processing} className="rv-btn-primary">
                                                {editWaveTarget ? 'Perbarui gelombang' : 'Simpan gelombang'}
                                            </button>
                                        </div>
                                    </form>
                                ) : null}
                            </article>
                        ))
                    )}
                </section>
            </EventLayout>
        </>
    );
}
