import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import MobilePortalPreview from '../../../components/events/MobilePortalPreview';
import DashboardLayout from '../../../layouts/DashboardLayout';
import EventLayout, { type EventPayload } from '../../../layouts/EventLayout';
import type { SharedProps } from '../../../types';

interface WizardProps {
    step: number;
    isNew: boolean;
    eventData: EventPayload;
}

const STEPS = [
    { num: 1, label: 'Info dasar' },
    { num: 2, label: 'Identitas' },
    { num: 3, label: 'Kategori' },
    { num: 4, label: 'Formulir' },
    { num: 5, label: 'Dokumen' },
    { num: 6, label: 'Pembayaran' },
    { num: 7, label: 'Terbitkan' },
];

export default function EventWizard({ step, isNew, eventData }: WizardProps) {
    const page = usePage<SharedProps>();
    const pageErrors = page.props.errors ?? {};
    const userVerified = Boolean(page.props.auth?.user?.verified ?? true);
    const event = eventData.event;
    const branding = eventData.branding;
    const portalBase = eventData.portalBase;
    const isLocked = event?.status === 'terbit';
    const isReadOnly = event?.status === 'selesai' || event?.status === 'diblokir';

    const [subCheck, setSubCheck] = useState<{
        checking: boolean;
        available?: boolean;
        reason?: string | null;
    }>({ checking: false });
    const [uploadNotice, setUploadNotice] = useState<string | null>(null);
    const [uploadError, setUploadError] = useState<string | null>(null);

    const basicsForm = useForm({
        judul: event?.judul ?? '',
        jenis: event?.jenis ?? 'lomba',
        deskripsi_singkat: event?.deskripsi_singkat ?? '',
        jadwal_teks: event?.jadwal_teks ?? '',
        lokasi: event?.lokasi ?? '',
        tanggal_mulai: event?.tanggal_mulai ?? '',
        tanggal_selesai: event?.tanggal_selesai ?? '',
        mode_akses_peserta: event?.mode_akses_peserta ?? 'dengan_akun',
    });

    const identityForm = useForm({
        subdomain: event?.subdomain_terpilih ? event.subdomain : '',
        template_slug: branding.template_slug ?? event?.jenis ?? 'lomba',
        nama_penyelenggara: branding.nama_penyelenggara ?? '',
        warna_utama: branding.warna_utama ?? '#2F5BD8',
        font_pasangan: branding.font_pasangan ?? 'inter',
    });

    const paymentForm = useForm({
        bank_nama: event?.bank_nama ?? '',
        rekening_nomor: event?.rekening_nomor ?? '',
        rekening_atas_nama: event?.rekening_atas_nama ?? '',
        info_pembayaran: event?.info_pembayaran ?? '',
        batas_bayar_jam: event?.batas_bayar_jam ?? 24,
    });

    const checkSubdomainAvailability = async () => {
        const candidate = identityForm.data.subdomain.trim().toLowerCase();
        if (!candidate) {
            setSubCheck({ checking: false, available: false, reason: 'Isi nama subdomain dulu.' });
            return;
        }
        setSubCheck({ checking: true });
        try {
            const qs = new URLSearchParams({ nama: candidate });
            if (event?.id) qs.set('event_id', String(event.id));
            const res = await fetch(`/dashboard/cek-subdomain?${qs.toString()}`, {
                headers: { Accept: 'application/json' },
            });
            const data = (await res.json()) as {
                available: boolean;
                normalized?: string;
                reason?: string | null;
            };
            if (data.normalized) {
                identityForm.setData('subdomain', data.normalized);
            }
            setSubCheck({
                checking: false,
                available: data.available,
                reason: data.reason ?? null,
            });
        } catch {
            setSubCheck({
                checking: false,
                available: false,
                reason: 'Gagal memeriksa ketersediaan subdomain.',
            });
        }
    };

    const submitBasics = (e: FormEvent) => {
        e.preventDefault();
        if (isNew || !event) {
            basicsForm.post('/dashboard/buat');
        } else {
            basicsForm.put(`/dashboard/event/${event.id}/buat/1`, {
                preserveScroll: true,
                onSuccess: () => router.visit(`/dashboard/event/${event.id}/buat/2`),
            });
        }
    };

    const submitIdentity = (e: FormEvent) => {
        e.preventDefault();
        if (!event) return;
        identityForm.put(`/dashboard/event/${event.id}/buat/2`, {
            preserveScroll: true,
            onSuccess: () => router.visit(`/dashboard/event/${event.id}/buat/3`),
        });
    };

    const submitPayment = (e: FormEvent) => {
        e.preventDefault();
        if (!event) return;
        paymentForm.put(`/dashboard/event/${event.id}/buat/6`, {
            preserveScroll: true,
            onSuccess: () => router.visit(`/dashboard/event/${event.id}/buat/7`),
        });
    };

    const handleUpload = (slot: 'logo' | 'poster' | 'qris', file: File | null) => {
        if (!file || !event) return;
        setUploadNotice(null);
        setUploadError(null);
        router.post(
            `/dashboard/event/${event.id}/media/${slot}`,
            { file },
            {
                forceFormData: true,
                preserveScroll: true,
                preserveState: true,
                onSuccess: () => setUploadNotice(`Gambar ${slot} berhasil diunggah.`),
                onError: (errors) =>
                    setUploadError(
                        errors.file ?? errors.slot ?? 'Gagal mengunggah gambar. Pastikan PNG/JPG/WebP maks. 2 MB.',
                    ),
            },
        );
    };

    const handlePublish = () => {
        if (!event) return;
        router.post(`/dashboard/event/${event.id}/terbitkan`);
    };

    const activeCategoryCount = eventData.categories.filter((c) => !c.diarsipkan_pada && c.kuota >= 1).length;
    const readyChecklist = [
        {
            label: 'Subdomain portal dipilih',
            ok: Boolean(event?.subdomain_terpilih),
        },
        {
            label: 'Tanggal mulai & selesai diisi',
            ok: Boolean(event?.tanggal_mulai && event?.tanggal_selesai),
        },
        {
            label: 'Minimal 1 kategori aktif dengan kuota >= 1',
            ok: activeCategoryCount >= 1,
        },
    ];

    const previewBranding = {
        ...branding,
        template_slug: identityForm.data.template_slug,
        nama_penyelenggara: identityForm.data.nama_penyelenggara || branding.nama_penyelenggara,
        warna_utama: identityForm.data.warna_utama,
        font_pasangan: identityForm.data.font_pasangan,
    };

    const stepper = (
        <nav aria-label="Langkah pembuatan event" className="mb-6 overflow-x-auto pb-1">
            <ol className="flex min-w-max items-center gap-2">
                {STEPS.map((item) => {
                    const active = item.num === step;
                    const disabled = isNew && item.num > 1;
                    const href = event ? `/dashboard/event/${event.id}/buat/${item.num}` : '#';
                    return (
                        <li key={item.num}>
                            {disabled ? (
                                <span className="inline-flex min-h-[44px] items-center gap-2 rounded-[var(--radius-control)] border border-[var(--line)] bg-[var(--bg-subtle)] px-3 text-[13px] text-[var(--ink-muted)]">
                                    <span>{item.num}.</span>
                                    <span>{item.label}</span>
                                </span>
                            ) : (
                                <Link
                                    href={href}
                                    aria-current={active ? 'step' : undefined}
                                    className={`inline-flex min-h-[44px] items-center gap-2 rounded-[var(--radius-control)] border px-3 text-[13px] font-medium transition-colors ${
                                        active
                                            ? 'border-[var(--accent)] bg-[#EEF2FF] text-[var(--accent)]'
                                            : 'border-[var(--line)] bg-[var(--bg)] text-[var(--ink)] hover:bg-[var(--bg-subtle)]'
                                    }`}
                                >
                                    <span>{item.num}.</span>
                                    <span>{item.label}</span>
                                </Link>
                            )}
                        </li>
                    );
                })}
            </ol>
        </nav>
    );

    const stepBody = (
        <div className={step >= 2 && event ? 'grid gap-6 lg:grid-cols-[minmax(0,1fr)_330px]' : ''}>
            <section className="rv-card p-5 sm:p-8">
                {step === 1 ? (
                    <form onSubmit={submitBasics} className="space-y-5">
                        <div>
                            <h2 className="text-[20px] font-semibold text-[var(--ink)]">
                                Langkah 1: Info dasar event
                            </h2>
                            <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                                Simpan sebagai draf terlebih dahulu. Anda dapat melengkapi detail lain secara bertahap.
                            </p>
                        </div>

                        <div>
                            <label htmlFor="ev-judul" className="rv-label">
                                Judul event
                            </label>
                            <input
                                id="ev-judul"
                                type="text"
                                required
                                maxLength={140}
                                value={basicsForm.data.judul}
                                onChange={(e) => basicsForm.setData('judul', e.target.value)}
                                className="rv-input"
                                placeholder="Contoh: Arkadia Design Cup 2027"
                                disabled={isReadOnly}
                            />
                            {basicsForm.errors.judul ? (
                                <p className="mt-1.5 text-[13px] text-[var(--danger)]">{basicsForm.errors.judul}</p>
                            ) : null}
                        </div>

                        <div>
                            <label htmlFor="ev-jenis" className="rv-label">
                                Jenis event
                            </label>
                            <select
                                id="ev-jenis"
                                value={basicsForm.data.jenis}
                                onChange={(e) => {
                                    const nextJenis = e.target.value;
                                    if (isNew) {
                                        basicsForm.setData({
                                            ...basicsForm.data,
                                            jenis: nextJenis,
                                            mode_akses_peserta:
                                                nextJenis === 'lomba' ? 'dengan_akun' : 'tanpa_akun',
                                        });
                                    } else {
                                        basicsForm.setData('jenis', nextJenis);
                                    }
                                }}
                                className="rv-input"
                                disabled={isLocked || isReadOnly}
                            >
                                <option value="lomba">Lomba</option>
                                <option value="seminar">Seminar &amp; talkshow</option>
                                <option value="komunitas">Kegiatan komunitas</option>
                            </select>
                            {isLocked ? (
                                <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
                                    Jenis event terkunci setelah diterbitkan.
                                </p>
                            ) : null}
                            {basicsForm.errors.jenis ? (
                                <p className="mt-1.5 text-[13px] text-[var(--danger)]">{basicsForm.errors.jenis}</p>
                            ) : null}
                        </div>

                        <div>
                            <label htmlFor="ev-mode-akses" className="rv-label">
                                Mode akses peserta
                            </label>
                            <select
                                id="ev-mode-akses"
                                value={basicsForm.data.mode_akses_peserta}
                                onChange={(e) =>
                                    basicsForm.setData('mode_akses_peserta', e.target.value)
                                }
                                className="rv-input"
                                disabled={isReadOnly}
                            >
                                <option value="dengan_akun">Dengan akun peserta (direkomendasikan untuk lomba)</option>
                                <option value="tanpa_akun">Tanpa akun (tautan status pendaftaran)</option>
                            </select>
                        </div>

                        <div>
                            <label htmlFor="ev-desc" className="rv-label">
                                Deskripsi singkat
                            </label>
                            <textarea
                                id="ev-desc"
                                rows={3}
                                maxLength={1000}
                                value={basicsForm.data.deskripsi_singkat}
                                onChange={(e) => basicsForm.setData('deskripsi_singkat', e.target.value)}
                                className="rv-input"
                                placeholder="Satu atau dua kalimat tentang event Anda."
                                disabled={isReadOnly}
                            />
                        </div>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <div>
                                <label htmlFor="ev-start" className="rv-label">
                                    Tanggal mulai
                                </label>
                                <input
                                    id="ev-start"
                                    type="date"
                                    value={basicsForm.data.tanggal_mulai}
                                    onChange={(e) => basicsForm.setData('tanggal_mulai', e.target.value)}
                                    className="rv-input"
                                    disabled={isReadOnly}
                                />
                            </div>
                            <div>
                                <label htmlFor="ev-end" className="rv-label">
                                    Tanggal selesai (WIB)
                                </label>
                                <input
                                    id="ev-end"
                                    type="date"
                                    value={basicsForm.data.tanggal_selesai}
                                    onChange={(e) => basicsForm.setData('tanggal_selesai', e.target.value)}
                                    className="rv-input"
                                    disabled={isReadOnly}
                                />
                                {basicsForm.errors.tanggal_selesai ? (
                                    <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                        {basicsForm.errors.tanggal_selesai}
                                    </p>
                                ) : null}
                            </div>
                        </div>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <div>
                                <label htmlFor="ev-jadwal" className="rv-label">
                                    Teks jadwal (opsional)
                                </label>
                                <input
                                    id="ev-jadwal"
                                    type="text"
                                    maxLength={160}
                                    value={basicsForm.data.jadwal_teks}
                                    onChange={(e) => basicsForm.setData('jadwal_teks', e.target.value)}
                                    className="rv-input"
                                    placeholder="Contoh: 12-14 September 2027"
                                    disabled={isReadOnly}
                                />
                            </div>
                            <div>
                                <label htmlFor="ev-lokasi" className="rv-label">
                                    Lokasi (opsional)
                                </label>
                                <input
                                    id="ev-lokasi"
                                    type="text"
                                    maxLength={200}
                                    value={basicsForm.data.lokasi}
                                    onChange={(e) => basicsForm.setData('lokasi', e.target.value)}
                                    className="rv-input"
                                    placeholder="Contoh: Aula Timur / Daring"
                                    disabled={isReadOnly}
                                />
                            </div>
                        </div>

                        {Object.keys(basicsForm.errors).length > 0 ? (
                            <div
                                role="alert"
                                className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318]"
                            >
                                {Object.values(basicsForm.errors).join(' ')}
                            </div>
                        ) : null}

                        <div className="flex flex-wrap justify-end gap-3 pt-2">
                            <button
                                type="submit"
                                disabled={basicsForm.processing || isReadOnly}
                                className="rv-btn-primary"
                            >
                                {isNew ? 'Simpan draf & lanjut' : 'Simpan & lanjut ke Identitas'}
                            </button>
                        </div>
                    </form>
                ) : null}

                {step === 2 && event ? (
                    <form onSubmit={submitIdentity} className="space-y-5">
                        <div>
                            <h2 className="text-[20px] font-semibold text-[var(--ink)]">
                                Langkah 2: Identitas &amp; alamat portal
                            </h2>
                            <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                                Pilih subdomain khusus event, template tampilan, warna utama, dan font.
                            </p>
                        </div>

                        <div>
                            <label htmlFor="ev-sub" className="rv-label">
                                Subdomain portal
                            </label>
                            <div className="flex flex-col gap-2 sm:flex-row">
                                <input
                                    id="ev-sub"
                                    type="text"
                                    required
                                    maxLength={40}
                                    value={identityForm.data.subdomain}
                                    onChange={(e) => {
                                        identityForm.setData('subdomain', e.target.value.toLowerCase());
                                        setSubCheck({ checking: false });
                                    }}
                                    className="rv-input flex-1"
                                    placeholder="arkadia-2027"
                                    disabled={isLocked || isReadOnly}
                                />
                                {!isLocked && !isReadOnly ? (
                                    <button
                                        type="button"
                                        onClick={checkSubdomainAvailability}
                                        disabled={subCheck.checking}
                                        className="rv-btn-secondary shrink-0"
                                    >
                                        {subCheck.checking ? 'Memeriksa...' : 'Cek ketersediaan'}
                                    </button>
                                ) : null}
                            </div>
                            <p className="mt-1 text-[13px] text-[var(--ink-muted)]">
                                Alamat lengkap: {identityForm.data.subdomain || 'nama-event'}.{portalBase}
                            </p>
                            {subCheck.available === true ? (
                                <p className="mt-1 text-[13px] text-[var(--success)]">
                                    Subdomain tersedia dan siap dipakai.
                                </p>
                            ) : subCheck.available === false && subCheck.reason ? (
                                <p className="mt-1 text-[13px] text-[var(--danger)]">{subCheck.reason}</p>
                            ) : null}
                            {identityForm.errors.subdomain ? (
                                <p className="mt-1 text-[13px] text-[var(--danger)]">
                                    {identityForm.errors.subdomain}
                                </p>
                            ) : null}
                        </div>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <div>
                                <label htmlFor="ev-template" className="rv-label">
                                    Template portal
                                </label>
                                <select
                                    id="ev-template"
                                    value={identityForm.data.template_slug}
                                    onChange={(e) => identityForm.setData('template_slug', e.target.value)}
                                    className="rv-input"
                                    disabled={isReadOnly}
                                >
                                    <option value="lomba">Lomba</option>
                                    <option value="seminar">Seminar</option>
                                    <option value="komunitas">Komunitas</option>
                                </select>
                            </div>
                            <div>
                                <label htmlFor="ev-font" className="rv-label">
                                    Pasangan font
                                </label>
                                <select
                                    id="ev-font"
                                    value={identityForm.data.font_pasangan}
                                    onChange={(e) => identityForm.setData('font_pasangan', e.target.value)}
                                    className="rv-input"
                                    disabled={isReadOnly}
                                >
                                    <option value="inter">Inter</option>
                                    <option value="geist">Geist</option>
                                    <option value="instrument_serif">Instrument Serif</option>
                                </select>
                            </div>
                        </div>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <div>
                                <label htmlFor="ev-orgname" className="rv-label">
                                    Nama penyelenggara
                                </label>
                                <input
                                    id="ev-orgname"
                                    type="text"
                                    maxLength={160}
                                    value={identityForm.data.nama_penyelenggara}
                                    onChange={(e) =>
                                        identityForm.setData('nama_penyelenggara', e.target.value)
                                    }
                                    className="rv-input"
                                    disabled={isReadOnly}
                                />
                            </div>
                            <div>
                                <label htmlFor="ev-color" className="rv-label">
                                    Warna utama (hex)
                                </label>
                                <input
                                    id="ev-color"
                                    type="text"
                                    maxLength={7}
                                    value={identityForm.data.warna_utama}
                                    onChange={(e) => identityForm.setData('warna_utama', e.target.value)}
                                    className="rv-input"
                                    placeholder="#2F5BD8"
                                    disabled={isReadOnly}
                                />
                                {identityForm.errors.warna_utama ? (
                                    <p className="mt-1 text-[13px] text-[var(--danger)]">
                                        {identityForm.errors.warna_utama}
                                    </p>
                                ) : null}
                            </div>
                        </div>

                        <div className="grid gap-4 border-t border-[var(--line)] pt-5 sm:grid-cols-2">
                            <div>
                                <label htmlFor="ev-logo" className="rv-label">
                                    Unggah logo (PNG/JPG/WebP, maks. 2 MB)
                                </label>
                                <input
                                    id="ev-logo"
                                    type="file"
                                    accept="image/png,image/jpeg,image/webp"
                                    disabled={isReadOnly}
                                    onChange={(e) => handleUpload('logo', e.target.files?.[0] ?? null)}
                                    className="block min-h-[44px] w-full text-[14px]"
                                />
                            </div>
                            <div>
                                <label htmlFor="ev-poster" className="rv-label">
                                    Unggah poster (dipakai juga untuk pratinjau WhatsApp)
                                </label>
                                <input
                                    id="ev-poster"
                                    type="file"
                                    accept="image/png,image/jpeg,image/webp"
                                    disabled={isReadOnly}
                                    onChange={(e) => handleUpload('poster', e.target.files?.[0] ?? null)}
                                    className="block min-h-[44px] w-full text-[14px]"
                                />
                            </div>
                        </div>

                        {uploadNotice ? (
                            <p className="text-[13px] text-[var(--success)]">{uploadNotice}</p>
                        ) : null}
                        {uploadError ? (
                            <p className="text-[13px] text-[var(--danger)]">{uploadError}</p>
                        ) : null}

                        {Object.keys(identityForm.errors).length > 0 ? (
                            <div
                                role="alert"
                                className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318]"
                            >
                                {Object.values(identityForm.errors).join(' ')}
                            </div>
                        ) : null}

                        <div className="flex flex-wrap justify-between gap-3 pt-2">
                            <Link href={`/dashboard/event/${event.id}/buat/1`} className="rv-btn-secondary">
                                Kembali
                            </Link>
                            <button
                                type="submit"
                                disabled={identityForm.processing || isReadOnly}
                                className="rv-btn-primary"
                            >
                                Simpan &amp; lanjut ke Kategori
                            </button>
                        </div>
                    </form>
                ) : null}

                {step === 3 && event ? (
                    <div className="space-y-5">
                        <div>
                            <h2 className="text-[20px] font-semibold text-[var(--ink)]">
                                Langkah 3: Kategori &amp; gelombang harga
                            </h2>
                            <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                                Saat ini ada {activeCategoryCount} kategori aktif. Event membutuhkan minimal satu kategori aktif dengan kuota minimal 1 untuk diterbitkan.
                            </p>
                        </div>
                        <div className="flex flex-wrap gap-3">
                            <Link href={`/dashboard/event/${event.id}/kategori`} className="rv-btn-primary">
                                Kelola kategori &amp; gelombang
                            </Link>
                            <Link href={`/dashboard/event/${event.id}/buat/4`} className="rv-btn-secondary">
                                Lanjut ke Formulir
                            </Link>
                        </div>
                    </div>
                ) : null}

                {step === 4 && event ? (
                    <div className="space-y-5">
                        <div>
                            <h2 className="text-[20px] font-semibold text-[var(--ink)]">
                                Langkah 4: Formulir pendaftaran
                            </h2>
                            <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                                Saat ini terdapat {eventData.formFields.filter((f) => !f.diarsipkan_pada).length} isian aktif (termasuk Nama lengkap dan Email bawaan sistem).
                            </p>
                        </div>
                        <div className="flex flex-wrap gap-3">
                            <Link href={`/dashboard/event/${event.id}/form`} className="rv-btn-primary">
                                Atur isian formulir
                            </Link>
                            <Link href={`/dashboard/event/${event.id}/buat/5`} className="rv-btn-secondary">
                                Lanjut ke Dokumen
                            </Link>
                        </div>
                    </div>
                ) : null}

                {step === 5 && event ? (
                    <div className="space-y-5">
                        <div>
                            <h2 className="text-[20px] font-semibold text-[var(--ink)]">
                                Langkah 5: Dokumen &amp; buku panduan
                            </h2>
                            <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                                Unggah buku panduan atau rulebook (PDF/PNG/JPG/WebP, maks. 10 MB), atau lewati langkah ini dan tambahkan nanti dari tab Konten.
                            </p>
                        </div>

                        {!isReadOnly ? (
                            <form
                                onSubmit={(e) => {
                                    e.preventDefault();
                                    const fd = new FormData(e.currentTarget);
                                    const formEl = e.currentTarget;
                                    router.post(`/dashboard/event/${event.id}/dokumen`, fd, {
                                        forceFormData: true,
                                        preserveScroll: true,
                                        onSuccess: () => {
                                            setUploadNotice('Dokumen berhasil diunggah.');
                                            formEl.reset();
                                        },
                                        onError: (errors) =>
                                            setUploadError(
                                                Object.values(errors).join(' ') || 'Gagal mengunggah dokumen.',
                                            ),
                                    });
                                }}
                                className="grid gap-3 rounded-[var(--radius-card)] border border-[var(--line)] bg-[var(--bg-subtle)] p-4 sm:grid-cols-2"
                            >
                                <div>
                                    <label htmlFor="wiz-doc-judul" className="rv-label">Judul dokumen</label>
                                    <input
                                        id="wiz-doc-judul"
                                        name="judul"
                                        type="text"
                                        required
                                        maxLength={140}
                                        className="rv-input"
                                        placeholder="Contoh: Buku Panduan Lomba"
                                    />
                                </div>
                                <div>
                                    <label htmlFor="wiz-doc-akses" className="rv-label">Akses</label>
                                    <select id="wiz-doc-akses" name="akses" defaultValue="umum" className="rv-input">
                                        <option value="umum">Umum (tampil di portal)</option>
                                        <option value="peserta">Khusus peserta</option>
                                    </select>
                                </div>
                                <div className="sm:col-span-2">
                                    <label htmlFor="wiz-doc-file" className="rv-label">Berkas (maks. 10 MB)</label>
                                    <input
                                        id="wiz-doc-file"
                                        name="file"
                                        type="file"
                                        required
                                        accept=".pdf,image/png,image/jpeg,image/webp"
                                        className="block min-h-[44px] w-full text-[14px]"
                                    />
                                </div>
                                <div className="flex justify-end sm:col-span-2">
                                    <button type="submit" className="rv-btn-secondary">
                                        Unggah dokumen
                                    </button>
                                </div>
                            </form>
                        ) : null}

                        {uploadNotice ? (
                            <p className="text-[13px] text-[var(--success)]">{uploadNotice}</p>
                        ) : null}
                        {uploadError ? (
                            <p role="alert" className="text-[13px] text-[var(--danger)]">{uploadError}</p>
                        ) : null}

                        {(eventData.documents ?? []).filter((d) => !d.diarsipkan_pada).length > 0 ? (
                            <ul className="divide-y divide-[var(--line)] rounded-[var(--radius-card)] border border-[var(--line)]">
                                {(eventData.documents ?? [])
                                    .filter((d) => !d.diarsipkan_pada)
                                    .map((doc) => (
                                        <li
                                            key={doc.id}
                                            className="flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 text-[14px]"
                                        >
                                            <span>
                                                <strong>{doc.judul}</strong> v{doc.versi} ({doc.akses})
                                            </span>
                                            <a
                                                href={`/dashboard/event/${event.id}/dokumen/${doc.id}/unduh`}
                                                className="text-[var(--accent)] hover:underline"
                                            >
                                                Unduh
                                            </a>
                                        </li>
                                    ))}
                            </ul>
                        ) : null}

                        <div className="flex flex-wrap justify-between gap-3">
                            <Link href={`/dashboard/event/${event.id}/buat/4`} className="rv-btn-secondary">
                                Kembali
                            </Link>
                            <div className="flex flex-wrap gap-2">
                                <Link href={`/dashboard/event/${event.id}/konten`} className="rv-btn-secondary">
                                    Buka tab Konten
                                </Link>
                                <Link href={`/dashboard/event/${event.id}/buat/6`} className="rv-btn-primary">
                                    Lanjut ke Pembayaran
                                </Link>
                            </div>
                        </div>
                    </div>
                ) : null}

                {step === 6 && event ? (
                    <form onSubmit={submitPayment} className="space-y-5">
                        <div>
                            <h2 className="text-[20px] font-semibold text-[var(--ink)]">
                                Langkah 6: Rekening &amp; batas bayar
                            </h2>
                            <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                                Uang pendaftaran masuk langsung ke rekening panitia. QRIS disimpan privat dan baru dibuka pada alur checkout Tahap 4.
                            </p>
                        </div>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <div>
                                <label htmlFor="ev-bank" className="rv-label">
                                    Nama bank / e-wallet
                                </label>
                                <input
                                    id="ev-bank"
                                    type="text"
                                    maxLength={80}
                                    value={paymentForm.data.bank_nama}
                                    onChange={(e) => paymentForm.setData('bank_nama', e.target.value)}
                                    className="rv-input"
                                    disabled={isReadOnly}
                                />
                            </div>
                            <div>
                                <label htmlFor="ev-rek" className="rv-label">
                                    Nomor rekening
                                </label>
                                <input
                                    id="ev-rek"
                                    type="text"
                                    maxLength={60}
                                    value={paymentForm.data.rekening_nomor}
                                    onChange={(e) => paymentForm.setData('rekening_nomor', e.target.value)}
                                    className="rv-input"
                                    disabled={isReadOnly}
                                />
                            </div>
                        </div>

                        <div className="grid gap-4 sm:grid-cols-2">
                            <div>
                                <label htmlFor="ev-an" className="rv-label">
                                    Atas nama rekening
                                </label>
                                <input
                                    id="ev-an"
                                    type="text"
                                    maxLength={120}
                                    value={paymentForm.data.rekening_atas_nama}
                                    onChange={(e) =>
                                        paymentForm.setData('rekening_atas_nama', e.target.value)
                                    }
                                    className="rv-input"
                                    disabled={isReadOnly}
                                />
                            </div>
                            <div>
                                <label htmlFor="ev-batas" className="rv-label">
                                    Batas waktu pembayaran
                                </label>
                                <select
                                    id="ev-batas"
                                    value={paymentForm.data.batas_bayar_jam}
                                    onChange={(e) =>
                                        paymentForm.setData('batas_bayar_jam', Number(e.target.value))
                                    }
                                    className="rv-input"
                                    disabled={isReadOnly}
                                >
                                    <option value={12}>12 jam</option>
                                    <option value={24}>24 jam</option>
                                    <option value={48}>48 jam</option>
                                </select>
                            </div>
                        </div>

                        <div>
                            <label htmlFor="ev-infopay" className="rv-label">
                                Catatan tambahan pembayaran
                            </label>
                            <textarea
                                id="ev-infopay"
                                rows={3}
                                maxLength={2000}
                                value={paymentForm.data.info_pembayaran}
                                onChange={(e) => paymentForm.setData('info_pembayaran', e.target.value)}
                                className="rv-input"
                                disabled={isReadOnly}
                            />
                        </div>

                        <div className="border-t border-[var(--line)] pt-4">
                            <label htmlFor="ev-qris" className="rv-label">
                                Unggah gambar QRIS (privat, maks. 2 MB)
                            </label>
                            <input
                                id="ev-qris"
                                type="file"
                                accept="image/png,image/jpeg,image/webp"
                                disabled={isReadOnly}
                                onChange={(e) => handleUpload('qris', e.target.files?.[0] ?? null)}
                                className="block min-h-[44px] w-full text-[14px]"
                            />
                            {eventData.qrisToken ? (
                                <p className="mt-1 text-[13px] text-[var(--success)]">
                                    Gambar QRIS sudah tersimpan secara privat.
                                </p>
                            ) : null}
                            {uploadNotice ? (
                                <p className="mt-1 text-[13px] text-[var(--success)]">{uploadNotice}</p>
                            ) : null}
                            {uploadError ? (
                                <p className="mt-1 text-[13px] text-[var(--danger)]">{uploadError}</p>
                            ) : null}
                        </div>

                        {Object.keys(paymentForm.errors).length > 0 ? (
                            <div
                                role="alert"
                                className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318]"
                            >
                                {Object.values(paymentForm.errors).join(' ')}
                            </div>
                        ) : null}

                        <div className="flex flex-wrap justify-between gap-3 pt-2">
                            <Link href={`/dashboard/event/${event.id}/buat/5`} className="rv-btn-secondary">
                                Kembali
                            </Link>
                            <button
                                type="submit"
                                disabled={paymentForm.processing || isReadOnly}
                                className="rv-btn-primary"
                            >
                                Simpan &amp; lanjut ke Terbitkan
                            </button>
                        </div>
                    </form>
                ) : null}

                {step === 7 && event ? (
                    <div className="space-y-5">
                        <div>
                            <h2 className="text-[20px] font-semibold text-[var(--ink)]">
                                Langkah 7: Tinjau &amp; terbitkan event
                            </h2>
                            <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                                Pastikan daftar pemeriksaan di bawah sudah lengkap sebelum menerbitkan portal publik.
                            </p>
                        </div>

                        <ul className="space-y-2 rounded-[var(--radius-card)] border border-[var(--line)] bg-[var(--bg-subtle)] p-4 text-[14px]">
                            {readyChecklist.map((item) => (
                                <li key={item.label} className="flex items-center justify-between gap-3">
                                    <span className="text-[var(--ink)]">{item.label}</span>
                                    <span
                                        className={`font-medium ${
                                            item.ok ? 'text-[var(--success)]' : 'text-[var(--danger)]'
                                        }`}
                                    >
                                        {item.ok ? 'Siap' : 'Belum'}
                                    </span>
                                </li>
                            ))}
                        </ul>

                        <div className="rounded-[var(--radius-card)] border border-[#F5D08A] bg-[#FFFAEB] p-4 text-[14px] leading-relaxed text-[#7A2E0E]">
                            Setelah event diterbitkan, <strong>subdomain ({event.subdomain}.{portalBase}) dan jenis event terkunci permanen</strong>.
                            Tanggal selesai hanya dapat diperpanjang maksimal 30 hari dari tanggal selesai awal. Setelah event selesai dan melewati masa tenggang 30 hari, portal otomatis menjadi arsip baca saja.
                        </div>

                        {event.status === 'draf' ? (
                            <p className="text-[14px] leading-relaxed text-[var(--ink-muted)]">
                                Paket Gratis berlaku untuk pendaftaran perorangan hingga 200 peserta. Pendaftaran tim atau kapasitas lebih besar memerlukan{' '}
                                <Link
                                    href={`/dashboard/event/${event.id}/paket`}
                                    className="font-medium text-[var(--ink)] underline"
                                >
                                    paket berbayar
                                </Link>
                                .
                            </p>
                        ) : null}

                        {!userVerified ? (
                            <div
                                role="alert"
                                className="rounded-[var(--radius-card)] border border-[#F5D08A] bg-[#FFFAEB] p-4 text-[14px] text-[#7A2E0E]"
                            >
                                Verifikasi email akun Anda terlebih dahulu sebelum menerbitkan event.
                            </div>
                        ) : null}

                        {Object.keys(pageErrors).length > 0 ? (
                            <div
                                role="alert"
                                className="rounded-[var(--radius-card)] border border-[#FECDCA] bg-[#FEF3F2] p-4 text-[14px] text-[#B42318]"
                            >
                                <p className="font-medium">Event belum dapat diterbitkan:</p>
                                <ul className="mt-1 list-disc pl-5">
                                    {Object.entries(pageErrors).map(([key, msg]) => (
                                        <li key={key}>{String(msg)}</li>
                                    ))}
                                </ul>
                            </div>
                        ) : null}

                        {event.status === 'terbit' ? (
                            <p className="text-[14px] font-medium text-[var(--success)]">
                                Event ini sudah diterbitkan.
                            </p>
                        ) : (
                            <div className="flex flex-wrap justify-between gap-3">
                                <Link href={`/dashboard/event/${event.id}/buat/6`} className="rv-btn-secondary">
                                    Kembali
                                </Link>
                                <button
                                    type="button"
                                    onClick={handlePublish}
                                    disabled={isReadOnly || !userVerified}
                                    className="rv-btn-primary"
                                >
                                    Terbitkan event
                                </button>
                            </div>
                        )}
                    </div>
                ) : null}
            </section>

            {step >= 2 && event ? (
                <MobilePortalPreview
                    judul={basicsForm.data.judul || event.judul}
                    subdomain={identityForm.data.subdomain || event.subdomain}
                    portalBase={portalBase}
                    deskripsi={basicsForm.data.deskripsi_singkat}
                    jadwal={basicsForm.data.jadwal_teks}
                    lokasi={basicsForm.data.lokasi}
                    branding={previewBranding}
                    categories={eventData.categories}
                />
            ) : null}
        </div>
    );

    if (isNew || !event) {
        return (
            <>
                <Head title="Buat event · Ranavault" />
                <DashboardLayout
                    title="Buat event baru"
                    description="Ikuti 7 langkah terpandu untuk menyiapkan portal pendaftaran event Anda."
                >
                    {stepper}
                    {stepBody}
                </DashboardLayout>
            </>
        );
    }

    return (
        <>
            <Head title={`Wizard · ${event.judul} · Ranavault`} />
            <EventLayout
                event={event}
                portalBase={portalBase}
                portalScheme={eventData.portalScheme}
                activeTab="wizard"
            >
                {stepper}
                {stepBody}
            </EventLayout>
        </>
    );
}
