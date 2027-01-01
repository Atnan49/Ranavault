import { Head, router, useForm } from '@inertiajs/react';
import { type FormEvent } from 'react';
import EventLayout, { type EventPayload } from '../../../layouts/EventLayout';

interface PengaturanProps {
    eventData: EventPayload;
    isOwner: boolean;
}

export default function EventPengaturan({ eventData, isOwner }: PengaturanProps) {
    const event = eventData.event!;
    const portalBase = eventData.portalBase;
    const isReadOnly = event.status === 'selesai' || event.status === 'diblokir';

    const form = useForm({
        judul: event.judul,
        deskripsi_singkat: event.deskripsi_singkat ?? '',
        jadwal_teks: event.jadwal_teks ?? '',
        lokasi: event.lokasi ?? '',
        tanggal_selesai: event.tanggal_selesai ?? '',
        mode_akses_peserta: event.mode_akses_peserta ?? 'tanpa_akun',
    });

    const submit = (e: FormEvent) => {
        e.preventDefault();
        form.put(`/dashboard/event/${event.id}/pengaturan`, { preserveScroll: true });
    };

    const handleArchive = () => {
        if (
            !window.confirm(
                `Tutup dan arsipkan "${event.judul}"? Portal publik akan berubah menjadi halaman arsip.`,
            )
        ) {
            return;
        }
        router.post(`/dashboard/event/${event.id}/arsipkan`);
    };

    const handleDeleteDraft = () => {
        if (!window.confirm(`Hapus permanen draf "${event.judul}"? Tindakan ini tidak dapat dibatalkan.`)) {
            return;
        }
        router.delete(`/dashboard/event/${event.id}`);
    };

    return (
        <>
            <Head title={`Pengaturan · ${event.judul} · Ranavault`} />
            <EventLayout
                event={event}
                portalBase={portalBase}
                portalScheme={eventData.portalScheme}
                activeTab="pengaturan"
            >
                <section className="rv-card p-5 sm:p-8">
                    <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                        Pengaturan event
                    </h2>
                    <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                        {event.status === 'terbit' && event.original_end_date
                            ? `Subdomain dan jenis event terkunci. Tanggal selesai awal: ${event.original_end_date} (maksimal perpanjangan +30 hari).`
                            : 'Perbarui informasi dasar dan batas waktu selesai event.'}
                    </p>

                    <form onSubmit={submit} className="mt-5 space-y-4">
                        <div>
                            <label htmlFor="set-judul" className="rv-label">Judul event</label>
                            <input
                                id="set-judul"
                                type="text"
                                required
                                maxLength={140}
                                value={form.data.judul}
                                disabled={isReadOnly}
                                onChange={(e) => form.setData('judul', e.target.value)}
                                className="rv-input"
                            />
                        </div>

                        <div>
                            <label htmlFor="set-desc" className="rv-label">Deskripsi singkat</label>
                            <textarea
                                id="set-desc"
                                rows={3}
                                maxLength={1000}
                                value={form.data.deskripsi_singkat}
                                disabled={isReadOnly}
                                onChange={(e) => form.setData('deskripsi_singkat', e.target.value)}
                                className="rv-input"
                            />
                        </div>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <div>
                                <label htmlFor="set-jadwal" className="rv-label">Teks jadwal</label>
                                <input
                                    id="set-jadwal"
                                    type="text"
                                    maxLength={160}
                                    value={form.data.jadwal_teks}
                                    disabled={isReadOnly}
                                    onChange={(e) => form.setData('jadwal_teks', e.target.value)}
                                    className="rv-input"
                                    placeholder="Contoh: 12-14 September 2027"
                                />
                            </div>
                            <div>
                                <label htmlFor="set-lokasi" className="rv-label">Lokasi</label>
                                <input
                                    id="set-lokasi"
                                    type="text"
                                    maxLength={200}
                                    value={form.data.lokasi}
                                    disabled={isReadOnly}
                                    onChange={(e) => form.setData('lokasi', e.target.value)}
                                    className="rv-input"
                                    placeholder="Contoh: Aula Timur / Daring"
                                />
                            </div>
                        </div>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <div>
                                <label htmlFor="set-end" className="rv-label">Tanggal selesai (WIB)</label>
                                <input
                                    id="set-end"
                                    type="date"
                                    value={form.data.tanggal_selesai}
                                    disabled={isReadOnly}
                                    onChange={(e) => form.setData('tanggal_selesai', e.target.value)}
                                    className="rv-input"
                                />
                                {form.errors.tanggal_selesai ? (
                                    <p className="mt-1 text-[13px] text-[var(--danger)]">
                                        {form.errors.tanggal_selesai}
                                    </p>
                                ) : null}
                            </div>
                            <div>
                                <label htmlFor="set-mode" className="rv-label">Mode akses peserta</label>
                                <select
                                    id="set-mode"
                                    value={form.data.mode_akses_peserta}
                                    disabled={isReadOnly}
                                    onChange={(e) => form.setData('mode_akses_peserta', e.target.value)}
                                    className="rv-input"
                                >
                                    <option value="tanpa_akun">Tanpa akun (tautan status)</option>
                                    <option value="dengan_akun">Dengan akun peserta (Tahap 4)</option>
                                </select>
                            </div>
                        </div>

                        {Object.keys(form.errors).length > 0 ? (
                            <div
                                role="alert"
                                className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318]"
                            >
                                {Object.values(form.errors).join(' ')}
                            </div>
                        ) : null}

                        {!isReadOnly ? (
                            <div className="flex justify-end pt-2">
                                <button type="submit" disabled={form.processing} className="rv-btn-primary">
                                    Simpan pengaturan
                                </button>
                            </div>
                        ) : null}
                    </form>
                </section>

                <section className="rv-card mt-6 space-y-4 border-[#FECDCA] p-5 sm:p-8">
                    <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                        Siklus hidup event
                    </h2>
                    {event.status === 'terbit' ? (
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <p className="max-w-[52ch] text-[14px] text-[var(--ink-muted)]">
                                Tutup dan arsipkan event lebih awal. Portal publik akan menampilkan halaman arsip, dan data tetap tersimpan sebagai baca saja.
                            </p>
                            <button
                                type="button"
                                onClick={handleArchive}
                                className="rv-btn-secondary text-[var(--danger)]"
                            >
                                Tutup &amp; Arsipkan Event
                            </button>
                        </div>
                    ) : null}

                    {event.status === 'draf' && isOwner ? (
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <p className="max-w-[52ch] text-[14px] text-[var(--ink-muted)]">
                                Hapus draf event ini secara permanen. Hanya pemilik organisasi yang dapat menghapus draf tanpa pendaftar.
                            </p>
                            <button
                                type="button"
                                onClick={handleDeleteDraft}
                                className="rv-btn-secondary text-[var(--danger)]"
                            >
                                Hapus draf
                            </button>
                        </div>
                    ) : null}

                    {event.status === 'selesai' ? (
                        <p className="text-[14px] text-[var(--ink-muted)]">
                            Event ini sudah selesai dan diarsipkan. Seluruh data bersifat baca saja.
                        </p>
                    ) : null}
                </section>
            </EventLayout>
        </>
    );
}
