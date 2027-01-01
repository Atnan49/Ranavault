import { Head, router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EventLayout, {
    type CategoryRecord,
    type EventSummaryRecord,
} from '../../../layouts/EventLayout';

interface KategoriProps {
    event: EventSummaryRecord;
    categories: CategoryRecord[];
    portalBase: string;
}

export default function EventKategori({ event, categories, portalBase }: KategoriProps) {
    const isReadOnly = event.status === 'selesai' || event.status === 'diblokir';
    const [waveCatId, setWaveCatId] = useState<number | null>(null);

    const catForm = useForm({
        nama: '',
        jenis: 'perorangan',
        anggota_min: 1,
        anggota_maks: 1,
        deskripsi: '',
        harga: 0,
        kuota: 50,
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

    const submitWave = (e: FormEvent, catId: number) => {
        e.preventDefault();
        waveForm.post(`/dashboard/event/${event.id}/kategori/${catId}/gelombang`, {
            preserveScroll: true,
            onSuccess: () => {
                waveForm.reset();
                setWaveCatId(null);
            },
        });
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
            <EventLayout event={event} portalBase={portalBase} activeTab="kategori">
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
                                    className="sm:col-span-2 rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318]"
                                >
                                    {Object.values(catForm.errors).join(' ')}
                                </div>
                            ) : null}

                            <div className="sm:col-span-2 flex justify-end">
                                <button type="submit" disabled={catForm.processing} className="rv-btn-primary">
                                    Tambah kategori
                                </button>
                            </div>
                        </form>
                    </section>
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
                                    {!isReadOnly ? (
                                        <div className="flex flex-wrap gap-2">
                                            <button
                                                type="button"
                                                onClick={() => setWaveCatId(waveCatId === cat.id ? null : cat.id)}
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
                                                                <button
                                                                    type="button"
                                                                    className="min-h-[36px] text-[var(--danger)] hover:underline"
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
                                                className="sm:col-span-2 rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318]"
                                            >
                                                {Object.values(waveForm.errors).join(' ')}
                                            </div>
                                        ) : null}
                                        <div className="sm:col-span-2 flex justify-end gap-2">
                                            <button
                                                type="button"
                                                onClick={() => setWaveCatId(null)}
                                                className="rv-btn-secondary"
                                            >
                                                Batal
                                            </button>
                                            <button type="submit" disabled={waveForm.processing} className="rv-btn-primary">
                                                Simpan gelombang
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
