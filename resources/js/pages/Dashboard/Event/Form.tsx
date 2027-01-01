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
    portalScheme?: string;
}

const FIELD_TYPES = [
    { value: 'teks_pendek', label: 'Teks pendek' },
    { value: 'teks_panjang', label: 'Teks panjang' },
    { value: 'angka', label: 'Angka' },
    { value: 'pilihan_tunggal', label: 'Pilihan tunggal' },
    { value: 'pilihan_ganda', label: 'Pilihan ganda' },
    { value: 'tanggal', label: 'Tanggal' },
    { value: 'whatsapp', label: 'WhatsApp' },
    { value: 'unggah_berkas', label: 'Unggah berkas' },
];

const needsOptions = (jenis: string) =>
    jenis === 'pilihan_tunggal' || jenis === 'pilihan_ganda';

export default function EventForm({
    event,
    formFields,
    portalBase,
    portalScheme,
}: FormProps) {
    const isReadOnly = event.status === 'selesai' || event.status === 'diblokir';
    const [opsiRaw, setOpsiRaw] = useState('');
    const [editingId, setEditingId] = useState<number | null>(null);
    const [editOpsiRaw, setEditOpsiRaw] = useState('');

    const form = useForm({
        label: '',
        jenis: 'teks_pendek',
        wajib: false,
        opsi_json: [] as string[],
    });

    const editForm = useForm({
        label: '',
        jenis: 'teks_pendek',
        wajib: false,
        opsi_json: [] as string[],
    });

    const submitField = (e: FormEvent) => {
        e.preventDefault();
        const opsi = needsOptions(form.data.jenis)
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

    const startEdit = (field: FormFieldRecord) => {
        setEditingId(field.id);
        editForm.clearErrors();
        editForm.setData({
            label: field.label,
            jenis: field.jenis,
            wajib: field.wajib,
            opsi_json: Array.isArray(field.opsi_json) ? field.opsi_json : [],
        });
        setEditOpsiRaw(Array.isArray(field.opsi_json) ? field.opsi_json.join('\n') : '');
    };

    const submitEdit = (e: FormEvent, fieldId: number) => {
        e.preventDefault();
        const opsi = needsOptions(editForm.data.jenis)
            ? editOpsiRaw
                  .split('\n')
                  .map((s) => s.trim())
                  .filter(Boolean)
            : [];
        editForm.transform((data) => ({ ...data, opsi_json: opsi }));
        editForm.put(`/dashboard/event/${event.id}/form/${fieldId}`, {
            preserveScroll: true,
            onSuccess: () => setEditingId(null),
        });
    };

    const activeFields = formFields.filter((f) => !f.diarsipkan_pada);

    return (
        <>
            <Head title={`Formulir · ${event.judul} · Ranavault`} />
            <EventLayout
                event={event}
                portalBase={portalBase}
                portalScheme={portalScheme}
                activeTab="form"
            >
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

                            {needsOptions(form.data.jenis) ? (
                                <div className="sm:col-span-2">
                                    <label htmlFor="ff-opsi" className="rv-label">
                                        Opsi pilihan (wajib, satu per baris)
                                    </label>
                                    <textarea
                                        id="ff-opsi"
                                        rows={3}
                                        value={opsiRaw}
                                        onChange={(e) => setOpsiRaw(e.target.value)}
                                        className="rv-input"
                                        placeholder={'Mahasiswa\nPelajar\nUmum'}
                                    />
                                    {form.errors.opsi_json ? (
                                        <p className="mt-1 text-[13px] text-[var(--danger)]">
                                            {form.errors.opsi_json}
                                        </p>
                                    ) : null}
                                </div>
                            ) : null}

                            <div className="flex items-center gap-3 sm:col-span-2">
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
                                    className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318] sm:col-span-2"
                                >
                                    {Object.values(form.errors).join(' ')}
                                </div>
                            ) : null}

                            <div className="flex justify-end sm:col-span-2">
                                <button type="submit" disabled={form.processing} className="rv-btn-primary">
                                    Tambah isian
                                </button>
                            </div>
                        </form>
                    </section>
                ) : null}

                <section className="rv-card mt-6 divide-y divide-[var(--line)]">
                    {activeFields.map((field, idx) => (
                        <div key={field.id} className="px-5 py-4">
                            <div className="flex flex-wrap items-center justify-between gap-3">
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
                                            <>
                                                <button
                                                    type="button"
                                                    className="rv-btn-secondary text-[13px]"
                                                    onClick={() =>
                                                        editingId === field.id
                                                            ? setEditingId(null)
                                                            : startEdit(field)
                                                    }
                                                >
                                                    {editingId === field.id ? 'Tutup' : 'Ubah'}
                                                </button>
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
                                            </>
                                        ) : null}
                                    </div>
                                ) : null}
                            </div>

                            {editingId === field.id && !field.is_system && !isReadOnly ? (
                                <form
                                    onSubmit={(e) => submitEdit(e, field.id)}
                                    className="mt-4 grid gap-3 border-t border-[var(--line)] pt-4 sm:grid-cols-2"
                                >
                                    <div>
                                        <label htmlFor={`edit-ff-label-${field.id}`} className="rv-label">
                                            Label isian
                                        </label>
                                        <input
                                            id={`edit-ff-label-${field.id}`}
                                            type="text"
                                            required
                                            maxLength={120}
                                            value={editForm.data.label}
                                            onChange={(e) => editForm.setData('label', e.target.value)}
                                            className="rv-input"
                                        />
                                    </div>
                                    <div>
                                        <label htmlFor={`edit-ff-jenis-${field.id}`} className="rv-label">
                                            Jenis isian
                                        </label>
                                        <select
                                            id={`edit-ff-jenis-${field.id}`}
                                            value={editForm.data.jenis}
                                            onChange={(e) => editForm.setData('jenis', e.target.value)}
                                            className="rv-input"
                                        >
                                            {FIELD_TYPES.map((t) => (
                                                <option key={t.value} value={t.value}>
                                                    {t.label}
                                                </option>
                                            ))}
                                        </select>
                                    </div>
                                    {needsOptions(editForm.data.jenis) ? (
                                        <div className="sm:col-span-2">
                                            <label htmlFor={`edit-ff-opsi-${field.id}`} className="rv-label">
                                                Opsi pilihan (wajib, satu per baris)
                                            </label>
                                            <textarea
                                                id={`edit-ff-opsi-${field.id}`}
                                                rows={3}
                                                value={editOpsiRaw}
                                                onChange={(e) => setEditOpsiRaw(e.target.value)}
                                                className="rv-input"
                                            />
                                        </div>
                                    ) : null}
                                    <div className="flex items-center gap-3 sm:col-span-2">
                                        <input
                                            id={`edit-ff-wajib-${field.id}`}
                                            type="checkbox"
                                            checked={editForm.data.wajib}
                                            onChange={(e) => editForm.setData('wajib', e.target.checked)}
                                            className="h-5 w-5"
                                        />
                                        <label htmlFor={`edit-ff-wajib-${field.id}`} className="text-[14px]">
                                            Wajib diisi peserta
                                        </label>
                                    </div>
                                    {Object.keys(editForm.errors).length > 0 ? (
                                        <div
                                            role="alert"
                                            className="rounded-[var(--radius-control)] border border-[#FECDCA] bg-[#FEF3F2] px-4 py-3 text-[13px] text-[#B42318] sm:col-span-2"
                                        >
                                            {Object.values(editForm.errors).join(' ')}
                                        </div>
                                    ) : null}
                                    <div className="flex justify-end gap-2 sm:col-span-2">
                                        <button
                                            type="button"
                                            className="rv-btn-secondary"
                                            onClick={() => setEditingId(null)}
                                        >
                                            Batal
                                        </button>
                                        <button
                                            type="submit"
                                            disabled={editForm.processing}
                                            className="rv-btn-primary"
                                        >
                                            Simpan perubahan
                                        </button>
                                    </div>
                                </form>
                            ) : null}
                        </div>
                    ))}
                </section>
            </EventLayout>
        </>
    );
}
