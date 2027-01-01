import { Head, router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EventLayout, {
    type EventSummaryRecord,
    type FormFieldRecord,
} from '../../../layouts/EventLayout';

interface FormProps {
    event: EventSummaryRecord;
    formFields: FormFieldRecord[];
    portalBase: string;
}

const FIELD_TYPES = [
    { value: 'teks_pendek', label: 'Teks pendek' },
    { value: 'paragraf', label: 'Paragraf' },
    { value: 'email', label: 'Email' },
    { value: 'nomor_hp', label: 'Nomor HP' },
    { value: 'pilihan_tunggal', label: 'Pilihan tunggal' },
    { value: 'kotak_centang', label: 'Kotak centang' },
    { value: 'tanggal', label: 'Tanggal' },
    { value: 'tautan', label: 'Tautan' },
];

export default function EventForm({ event, formFields, portalBase }: FormProps) {
    const isReadOnly = event.status === 'selesai' || event.status === 'diblokir';
    const [opsiRaw, setOpsiRaw] = useState('');

    const form = useForm({
        label: '',
        jenis: 'teks_pendek',
        wajib: false,
        opsi_json: [] as string[],
    });

    const submitField = (e: FormEvent) => {
        e.preventDefault();
        const opsi = form.data.jenis === 'pilihan_tunggal'
            ? opsiRaw
                  .split('\n')
                  .map((s) => s.trim())
                  .filter(Boolean)
            : [];
        form.transform((data) => ({ ...data, opsi_json: opsi }));
        form.post(`/dashboard/event/${event.id}/form`, {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                setOpsiRaw('');
            },
        });
    };

    const activeFields = formFields.filter((f) => !f.diarsipkan_pada);

    return (
        <>
            <Head title={`Formulir · ${event.judul} · Ranavault`} />
            <EventLayout event={event} portalBase={portalBase} activeTab="form">
                {!isReadOnly ? (
                    <section className="rv-card p-5 sm:p-8">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Tambah isian formulir
                        </h2>
                        <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                            Sistem menolak permintaan kata sandi, PIN, OTP, CVV, dan nomor kartu.
                        </p>
                        <form onSubmit={submitField} className="mt-4 grid gap-4 sm:grid-cols-2">
                            <div>
                                <label htmlFor="ff-label" className="rv-label">Label isian</label>
                                <input
                                    id="ff-label"
                                    type="text"
                                    required
                                    maxLength={120}
                                    value={form.data.label}
                                    onChange={(e) => form.setData('label', e.target.value)}
                                    className="rv-input"
                                    placeholder="Contoh: Asal kampus atau sekolah"
                                />
                                {form.errors.label ? (
                                    <p className="mt-1 text-[13px] text-[var(--danger)]">{form.errors.label}</p>
                                ) : null}
                            </div>

                            <div>
                                <label htmlFor="ff-jenis" className="rv-label">Jenis isian</label>
                                <select
                                    id="ff-jenis"
                                    value={form.data.jenis}
                                    onChange={(e) => form.setData('jenis', e.target.value)}
                                    className="rv-input"
                                >
                                    {FIELD_TYPES.map((t) => (
                                        <option key={t.value} value={t.value}>
                                            {t.label}
                                        </option>
                                    ))}
                                </select>
                            </div>

                            {form.data.jenis === 'pilihan_tunggal' ? (
                                <div className="sm:col-span-2">
                                    <label htmlFor="ff-opsi" className="rv-label">
                                        Opsi pilihan (satu per baris)
                                    </label>
                                    <textarea
                                        id="ff-opsi"
                                        rows={3}
                                        value={opsiRaw}
                                        onChange={(e) => setOpsiRaw(e.target.value)}
                                        className="rv-input"
                                        placeholder={'Mahasiswa\nPelajar\nUmum'}
                                    />
                                </div>
                            ) : null}

                            <div className="sm:col-span-2 flex items-center gap-3">
                                <input
                                    id="ff-wajib"
                                    type="checkbox"
                                    checked={form.data.wajib}
                                    onChange={(e) => form.setData('wajib', e.target.checked)}
                                    className="h-5 w-5"
                                />
                                <label htmlFor="ff-wajib" className="text-[14px] text-[var(--ink)]">
                                    Wajib diisi peserta
                                </label>
                            </div>

                            {Object.keys(form.errors).length > 0 ? (
                                <div
                                    role="alert"
                                    className="sm:col-span-2 rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318]"
                                >
                                    {Object.values(form.errors).join(' ')}
                                </div>
                            ) : null}

                            <div className="sm:col-span-2 flex justify-end">
                                <button type="submit" disabled={form.processing} className="rv-btn-primary">
                                    Tambah isian
                                </button>
                            </div>
                        </form>
                    </section>
                ) : null}

                <section className="rv-card mt-6 divide-y divide-[var(--line)]">
                    {activeFields.map((field, idx) => (
                        <div
                            key={field.id}
                            className="flex flex-wrap items-center justify-between gap-3 px-5 py-4"
                        >
                            <div>
                                <p className="text-[15px] font-medium text-[var(--ink)]">
                                    {field.label}{' '}
                                    {field.wajib ? (
                                        <span className="text-[12px] font-normal text-[var(--danger)]">
                                            (Wajib)
                                        </span>
                                    ) : null}
                                    {field.is_system ? (
                                        <span className="ml-2 rounded-full border border-[var(--line)] bg-[var(--bg-subtle)] px-2 py-0.5 text-[11px] font-normal text-[var(--ink-muted)]">
                                            Bawaan sistem
                                        </span>
                                    ) : null}
                                </p>
                                <p className="text-[13px] text-[var(--ink-muted)]">
                                    {FIELD_TYPES.find((t) => t.value === field.jenis)?.label ?? field.jenis}
                                </p>
                            </div>

                            {!isReadOnly ? (
                                <div className="flex flex-wrap gap-2">
                                    <button
                                        type="button"
                                        disabled={idx === 0}
                                        className="rv-btn-secondary text-[13px]"
                                        onClick={() =>
                                            router.post(
                                                `/dashboard/event/${event.id}/form/${field.id}/geser`,
                                                { arah: 'up' },
                                                { preserveScroll: true },
                                            )
                                        }
                                    >
                                        Naik
                                    </button>
                                    <button
                                        type="button"
                                        disabled={idx === activeFields.length - 1}
                                        className="rv-btn-secondary text-[13px]"
                                        onClick={() =>
                                            router.post(
                                                `/dashboard/event/${event.id}/form/${field.id}/geser`,
                                                { arah: 'down' },
                                                { preserveScroll: true },
                                            )
                                        }
                                    >
                                        Turun
                                    </button>
                                    {!field.is_system ? (
                                        <button
                                            type="button"
                                            className="rv-btn-secondary text-[13px] text-[var(--danger)]"
                                            onClick={() => {
                                                if (window.confirm(`Arsipkan isian "${field.label}"?`)) {
                                                    router.post(
                                                        `/dashboard/event/${event.id}/form/${field.id}/arsipkan`,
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
                            ) : null}
                        </div>
                    ))}
                </section>
            </EventLayout>
        </>
    );
}
