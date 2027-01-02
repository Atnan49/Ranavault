import { Head, Link, useForm } from '@inertiajs/react';
import { type FormEvent } from 'react';
import EventLayout, { type EventPayload } from '../../../layouts/EventLayout';

interface ShowProps {
    eventData: EventPayload;
    canManageEvents: boolean;
    pendingVerificationCount?: number;
}

interface TimelineItem {
    tanggal: string;
    judul: string;
}

interface FaqItem {
    tanya: string;
    jawab: string;
}

const PHASE_COPY: Record<string, string> = {
    draf: 'Draf (belum dapat diakses publik)',
    buka: 'Terbit & pendaftaran dibuka',
    tenggang: 'Masa tenggang (pendaftaran ditutup, bukti bayar lama masih diterima)',
    arsip: 'Selesai & diarsipkan',
    diblokir: 'Diblokir',
};

export default function EventShow({
    eventData,
    canManageEvents,
    pendingVerificationCount = 0,
}: ShowProps) {
    const event = eventData.event!;
    const portalBase = eventData.portalBase;
    const isReadOnly = event.status === 'selesai' || event.status === 'diblokir';

    const linSection = eventData.sections.find((s) => s.jenis === 'linimasa');
    const faqSection = eventData.sections.find((s) => s.jenis === 'faq');
    const konSection = eventData.sections.find((s) => s.jenis === 'kontak');

    const initialLin = Array.isArray(linSection?.isi_json)
        ? (linSection.isi_json as TimelineItem[])
        : [];
    const initialFaq = Array.isArray(faqSection?.isi_json)
        ? (faqSection.isi_json as FaqItem[])
        : [];
    const initialKon =
        konSection?.isi_json && typeof konSection.isi_json === 'object'
            ? (konSection.isi_json as { email?: string; whatsapp?: string; instagram?: string })
            : {};

    const form = useForm({
        linimasa: initialLin.length > 0 ? initialLin : [{ tanggal: '', judul: '' }],
        faq: initialFaq.length > 0 ? initialFaq : [{ tanya: '', jawab: '' }],
        kontak: {
            email: initialKon.email ?? '',
            whatsapp: initialKon.whatsapp ?? '',
            instagram: initialKon.instagram ?? '',
        },
        tampil_linimasa: linSection?.tampil ?? true,
        tampil_faq: faqSection?.tampil ?? true,
        tampil_kontak: konSection?.tampil ?? true,
    });

    const submitSections = (e: FormEvent) => {
        e.preventDefault();
        form.put(`/dashboard/event/${event.id}/bagian`, { preserveScroll: true });
    };

    const activeCats = eventData.categories.filter((c) => !c.diarsipkan_pada);
    const totalSeats = activeCats.reduce((acc, c) => acc + c.kuota, 0);
    const usedSeats = activeCats.reduce((acc, c) => acc + c.terisi, 0);

    return (
        <>
            <Head title={`${event.judul} · Ranavault`} />
            <EventLayout
                event={event}
                portalBase={portalBase}
                portalScheme={eventData.portalScheme}
                activeTab="ringkasan"
                pendingVerificationCount={pendingVerificationCount}
            >
                <div className="grid gap-4 sm:grid-cols-3">
                    <div className="rv-card p-5">
                        <p className="text-[13px] text-[var(--ink-muted)]">Status portal</p>
                        <p className="mt-1 text-[16px] font-semibold text-[var(--ink)]">
                            {PHASE_COPY[event.phase] ?? event.status}
                        </p>
                    </div>
                    <div className="rv-card p-5">
                        <p className="text-[13px] text-[var(--ink-muted)]">Kategori aktif</p>
                        <p className="mt-1 text-[24px] font-semibold text-[var(--ink)]">
                            {activeCats.length}
                        </p>
                    </div>
                    <div className="rv-card p-5">
                        <p className="text-[13px] text-[var(--ink-muted)]">Kuota terisi</p>
                        <p className="mt-1 text-[24px] font-semibold text-[var(--ink)]">
                            {usedSeats} / {totalSeats}
                        </p>
                    </div>
                </div>

                {canManageEvents ? (
                    <form onSubmit={submitSections} className="rv-card mt-6 space-y-6 p-5 sm:p-8">
                        <div className="flex flex-wrap items-start justify-between gap-3">
                            <div>
                                <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                                    Konten halaman portal
                                </h2>
                                <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                                    Atur linimasa, tanya jawab (FAQ), dan kontak panitia yang tampil di portal publik.
                                </p>
                            </div>
                            <Link href={`/dashboard/event/${event.id}/buat/7`} className="rv-btn-secondary text-[14px]">
                                Buka wizard terbit
                            </Link>
                        </div>

                        <fieldset className="space-y-3 border-t border-[var(--line)] pt-5">
                            <legend className="text-[15px] font-semibold text-[var(--ink)]">
                                Linimasa
                            </legend>
                            {form.data.linimasa.map((row, idx) => (
                                <div key={idx} className="grid gap-3 sm:grid-cols-[180px_minmax(0,1fr)_auto]">
                                    <input
                                        aria-label={`Tanggal linimasa ${idx + 1}`}
                                        type="text"
                                        placeholder="10 Agt 2027"
                                        value={row.tanggal}
                                        disabled={isReadOnly}
                                        onChange={(e) => {
                                            const next = [...form.data.linimasa];
                                            next[idx] = { ...next[idx], tanggal: e.target.value };
                                            form.setData('linimasa', next);
                                        }}
                                        className="rv-input"
                                    />
                                    <input
                                        aria-label={`Judul linimasa ${idx + 1}`}
                                        type="text"
                                        placeholder="Pendaftaran dibuka"
                                        value={row.judul}
                                        disabled={isReadOnly}
                                        onChange={(e) => {
                                            const next = [...form.data.linimasa];
                                            next[idx] = { ...next[idx], judul: e.target.value };
                                            form.setData('linimasa', next);
                                        }}
                                        className="rv-input"
                                    />
                                    {!isReadOnly ? (
                                        <button
                                            type="button"
                                            className="rv-btn-secondary text-[14px]"
                                            onClick={() =>
                                                form.setData(
                                                    'linimasa',
                                                    form.data.linimasa.filter((_, i) => i !== idx),
                                                )
                                            }
                                        >
                                            Hapus
                                        </button>
                                    ) : null}
                                </div>
                            ))}
                            {!isReadOnly ? (
                                <button
                                    type="button"
                                    className="rv-btn-secondary text-[14px]"
                                    onClick={() =>
                                        form.setData('linimasa', [
                                            ...form.data.linimasa,
                                            { tanggal: '', judul: '' },
                                        ])
                                    }
                                >
                                    Tambah linimasa
                                </button>
                            ) : null}
                        </fieldset>

                        <fieldset className="space-y-3 border-t border-[var(--line)] pt-5">
                            <legend className="text-[15px] font-semibold text-[var(--ink)]">
                                Tanya jawab (FAQ)
                            </legend>
                            {form.data.faq.map((row, idx) => (
                                <div key={idx} className="space-y-2 rounded-[var(--radius-control)] border border-[var(--line)] p-3">
                                    <input
                                        aria-label={`Pertanyaan FAQ ${idx + 1}`}
                                        type="text"
                                        placeholder="Pertanyaan"
                                        value={row.tanya}
                                        disabled={isReadOnly}
                                        onChange={(e) => {
                                            const next = [...form.data.faq];
                                            next[idx] = { ...next[idx], tanya: e.target.value };
                                            form.setData('faq', next);
                                        }}
                                        className="rv-input"
                                    />
                                    <textarea
                                        aria-label={`Jawaban FAQ ${idx + 1}`}
                                        rows={2}
                                        placeholder="Jawaban singkat"
                                        value={row.jawab}
                                        disabled={isReadOnly}
                                        onChange={(e) => {
                                            const next = [...form.data.faq];
                                            next[idx] = { ...next[idx], jawab: e.target.value };
                                            form.setData('faq', next);
                                        }}
                                        className="rv-input"
                                    />
                                    {!isReadOnly ? (
                                        <button
                                            type="button"
                                            className="rv-btn-secondary text-[14px]"
                                            onClick={() =>
                                                form.setData(
                                                    'faq',
                                                    form.data.faq.filter((_, i) => i !== idx),
                                                )
                                            }
                                        >
                                            Hapus FAQ
                                        </button>
                                    ) : null}
                                </div>
                            ))}
                            {!isReadOnly ? (
                                <button
                                    type="button"
                                    className="rv-btn-secondary text-[14px]"
                                    onClick={() =>
                                        form.setData('faq', [...form.data.faq, { tanya: '', jawab: '' }])
                                    }
                                >
                                    Tambah FAQ
                                </button>
                            ) : null}
                        </fieldset>

                        <fieldset className="grid gap-4 border-t border-[var(--line)] pt-5 sm:grid-cols-3">
                            <legend className="mb-2 text-[15px] font-semibold text-[var(--ink)]">
                                Kontak panitia
                            </legend>
                            <div>
                                <label htmlFor="kon-email" className="rv-label">Email</label>
                                <input
                                    id="kon-email"
                                    type="email"
                                    value={form.data.kontak.email}
                                    disabled={isReadOnly}
                                    onChange={(e) =>
                                        form.setData('kontak', { ...form.data.kontak, email: e.target.value })
                                    }
                                    className="rv-input"
                                />
                            </div>
                            <div>
                                <label htmlFor="kon-wa" className="rv-label">WhatsApp</label>
                                <input
                                    id="kon-wa"
                                    type="text"
                                    value={form.data.kontak.whatsapp}
                                    disabled={isReadOnly}
                                    onChange={(e) =>
                                        form.setData('kontak', { ...form.data.kontak, whatsapp: e.target.value })
                                    }
                                    className="rv-input"
                                />
                            </div>
                            <div>
                                <label htmlFor="kon-ig" className="rv-label">Instagram</label>
                                <input
                                    id="kon-ig"
                                    type="text"
                                    value={form.data.kontak.instagram}
                                    disabled={isReadOnly}
                                    onChange={(e) =>
                                        form.setData('kontak', { ...form.data.kontak, instagram: e.target.value })
                                    }
                                    className="rv-input"
                                />
                            </div>
                        </fieldset>

                        {Object.keys(form.errors).length > 0 ? (
                            <div
                                role="alert"
                                className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318]"
                            >
                                {Object.values(form.errors).join(' ')}
                            </div>
                        ) : null}

                        {!isReadOnly ? (
                            <div className="flex justify-end">
                                <button type="submit" disabled={form.processing} className="rv-btn-primary">
                                    Simpan konten halaman
                                </button>
                            </div>
                        ) : null}
                    </form>
                ) : null}
            </EventLayout>
        </>
    );
}
