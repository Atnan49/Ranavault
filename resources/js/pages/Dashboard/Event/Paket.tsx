import { Head, Link, router, usePoll } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import EventLayout, { type EventSummaryRecord } from '../../../layouts/EventLayout';

interface Pilihan {
    slug: string;
    label: string;
    harga: number;
}

interface Pesanan {
    kode: string;
    paket: string | null;
    jumlah: number;
    status: string;
    bayar_url: string | null;
    metode_bayar: string | null;
    dibuat_pada: string;
    berlaku_sampai: string | null;
}

interface PaketProps {
    event: EventSummaryRecord;
    portalBase: string;
    portalScheme: string;
    pilihan: Pilihan[];
    paketEvent: string;
    paketAktif: string | null;
    perluBayar: boolean;
    pembayaranAktif: boolean;
    modeUji: boolean;
    pesanan: Pesanan[];
}

const STATUS_LABEL: Record<string, string> = {
    menunggu: 'Menunggu pembayaran',
    lunas: 'Lunas',
    gagal: 'Gagal',
    kedaluwarsa: 'Kedaluwarsa',
    dikembalikan: 'Dana dikembalikan',
};

const rupiah = (jumlah: number) => `Rp${jumlah.toLocaleString('id-ID')}`;

const tanggal = (nilai: string) =>
    new Date(nilai.replace(/\[.*\]$/, '')).toLocaleString('id-ID', {
        dateStyle: 'medium',
        timeStyle: 'short',
        timeZone: 'Asia/Jakarta',
    });

export default function EventPaket({
    event,
    portalBase,
    portalScheme,
    pilihan,
    paketEvent,
    paketAktif,
    perluBayar,
    pembayaranAktif,
    modeUji,
    pesanan,
}: PaketProps) {
    const [memproses, setMemproses] = useState<string | null>(null);
    const selesai = event.status === 'selesai' || event.status === 'diblokir';
    const sudahBerpaket = paketAktif !== null || paketEvent !== 'gratis';
    const menunggu = pesanan.some((p) => p.status === 'menunggu');

    const { start, stop } = usePoll(10_000, {}, { autoStart: false });
    useEffect(() => {
        if (menunggu) start();
        else stop();
        return stop;
    }, [menunggu, start, stop]);

    const beli = (slug: string) => {
        setMemproses(slug);
        router.post(
            `/dashboard/event/${event.id}/paket`,
            { paket: slug },
            { preserveScroll: true, onFinish: () => setMemproses(null) },
        );
    };

    const periksa = (kode: string) =>
        router.get(
            `/dashboard/event/${event.id}/paket`,
            { order_id: kode },
            { preserveScroll: true },
        );

    return (
        <>
            <Head title={`Paket · ${event.judul} · Ranavault`} />
            <EventLayout
                event={event}
                portalBase={portalBase}
                portalScheme={portalScheme}
                activeTab="paket"
            >
                <section className="rv-card p-5 sm:p-8">
                    <h2 className="text-[18px] font-semibold text-[var(--ink)]">Paket event</h2>
                    <p className="mt-1 text-[14px] text-[var(--ink-muted)]">
                        {sudahBerpaket
                            ? `Event ini memakai ${paketAktif ?? 'paket berbayar'}.`
                            : perluBayar
                              ? 'Event ini memakai pendaftaran tim atau kuota di atas 200 peserta, sehingga memerlukan paket berbayar.'
                              : 'Event ini masih muat di paket Gratis. Paket berbayar membuka pendaftaran tim dan kuota di atas 200 peserta.'}
                    </p>

                    {modeUji && pembayaranAktif ? (
                        <p className="mt-4 rounded-[var(--radius-card)] border border-[#F5D08A] bg-[#FFFAEB] p-4 text-[14px] text-[#7A2E0E]">
                            Mode uji coba Midtrans. Tidak ada uang sungguhan yang berpindah.
                        </p>
                    ) : null}

                    {!sudahBerpaket && !selesai ? (
                        <>
                            {!pembayaranAktif ? (
                                <p
                                    role="alert"
                                    className="mt-4 rounded-[var(--radius-card)] border border-[#F5D08A] bg-[#FFFAEB] p-4 text-[14px] text-[#7A2E0E]"
                                >
                                    Pembayaran online belum aktif.
                                </p>
                            ) : null}
                            <ul className="mt-5 grid gap-4 sm:grid-cols-2">
                                {pilihan.map((p) => (
                                    <li
                                        key={p.slug}
                                        className="flex flex-col justify-between gap-4 rounded-[var(--radius-card)] border border-[var(--line)] p-5"
                                    >
                                        <div>
                                            <p className="text-[14px] font-medium text-[var(--ink-muted)]">
                                                {p.label}
                                            </p>
                                            <p className="mt-1 text-[24px] font-semibold text-[var(--ink)]">
                                                {rupiah(p.harga)}
                                            </p>
                                        </div>
                                        <button
                                            type="button"
                                            onClick={() => beli(p.slug)}
                                            disabled={!pembayaranAktif || memproses !== null}
                                            className="rv-btn-primary"
                                        >
                                            {memproses === p.slug
                                                ? 'Membuka pembayaran…'
                                                : event.status === 'draf'
                                                  ? 'Bayar & terbitkan'
                                                  : 'Bayar'}
                                        </button>
                                    </li>
                                ))}
                            </ul>
                            {event.status === 'draf' ? (
                                <p className="mt-3 text-[13px] text-[var(--ink-muted)]">
                                    Portal terbit otomatis setelah pembayaran lunas jika semua langkah
                                    wizard sudah lengkap. Subdomain dan jenis event terkunci setelah
                                    terbit.
                                </p>
                            ) : null}
                        </>
                    ) : null}

                    {sudahBerpaket && event.status === 'draf' ? (
                        <Link
                            href={`/dashboard/event/${event.id}/buat/7`}
                            className="rv-btn-primary mt-5"
                        >
                            Lanjut terbitkan
                        </Link>
                    ) : null}
                </section>

                {pesanan.length > 0 ? (
                    <section className="rv-card mt-5 p-5 sm:p-8">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Riwayat pembayaran
                        </h2>
                        <ul className="mt-4 divide-y divide-[var(--line)]">
                            {pesanan.map((p) => (
                                <li
                                    key={p.kode}
                                    className="flex flex-col gap-3 py-4 sm:flex-row sm:items-center sm:justify-between"
                                >
                                    <div className="text-[14px]">
                                        <p className="font-medium text-[var(--ink)]">
                                            {p.paket} · {rupiah(p.jumlah)}
                                        </p>
                                        <p className="mt-1 text-[var(--ink-muted)]">
                                            {STATUS_LABEL[p.status] ?? p.status} ·{' '}
                                            {tanggal(p.dibuat_pada)}
                                            {p.berlaku_sampai
                                                ? ` · berlaku sampai ${tanggal(p.berlaku_sampai)}`
                                                : ''}
                                        </p>
                                        <p className="mt-1 break-all text-[12px] text-[var(--ink-muted)]">
                                            {p.kode}
                                        </p>
                                    </div>
                                    {p.status === 'menunggu' ? (
                                        <div className="flex flex-wrap gap-2">
                                            <button
                                                type="button"
                                                onClick={() => periksa(p.kode)}
                                                className="rv-btn-secondary text-[14px]"
                                            >
                                                Periksa status
                                            </button>
                                            {p.bayar_url ? (
                                                <a
                                                    href={p.bayar_url}
                                                    className="rv-btn-primary text-[14px]"
                                                >
                                                    Lanjutkan bayar
                                                </a>
                                            ) : null}
                                        </div>
                                    ) : null}
                                </li>
                            ))}
                        </ul>
                    </section>
                ) : null}
            </EventLayout>
        </>
    );
}
