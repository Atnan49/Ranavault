import { Head, Link, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import {
    KomunitasIllustration,
    LombaIllustration,
    PillArrow,
    PlayfulEyes,
    SeminarIllustration,
} from '../components/landing/FigCraftArt';
import LandingFooter from '../components/landing/LandingFooter';
import LandingNav from '../components/landing/LandingNav';
import { Reveal } from '../components/landing/Reveal';
import type { SharedProps } from '../types';

interface PortalIdentity {
    id: 'lomba' | 'seminar' | 'komunitas';
    kind: string;
    address: string;
    accent: string;
    name: string;
    meta: string;
    tagline: string;
    schedule: string;
    cta: string;
    categories: {
        name: string;
        detail: string;
        price: string;
        remaining: string;
    }[];
}

const PORTAL_IDENTITIES: PortalIdentity[] = [
    {
        id: 'lomba',
        kind: 'Lomba',
        address: 'arkadia.ranavault.com',
        accent: '#DAC6F9',
        name: 'Arkadia Fest 2027',
        meta: 'Lomba · Himpunan Informatika',
        tagline: 'Kompetisi aplikasi web dan desain antarmuka tingkat mahasiswa.',
        schedule: 'Tutup 18 Des 2026 · Daring & Auditorium C',
        cta: 'Daftar Lomba',
        categories: [
            {
                name: 'Web Application',
                detail: 'Tim 1 hingga 3 orang · Gelombang 2',
                price: 'Rp85.000',
                remaining: '10 tim tersisa',
            },
            {
                name: 'UI/UX Design',
                detail: 'Tim 1 hingga 3 orang · Gelombang 2',
                price: 'Rp75.000',
                remaining: '12 tim tersisa',
            },
        ],
    },
    {
        id: 'seminar',
        kind: 'Seminar',
        address: 'forumproduk.ranavault.com',
        accent: '#A6E8CD',
        name: 'Forum Produk Nusantara',
        meta: 'Seminar · Komunitas Produk Kampus',
        tagline: 'Diskusi terbuka bersama praktisi desain dan rekayasa perangkat lunak.',
        schedule: '24 Jan 2027 · Aula Fakultas Ekonomi',
        cta: 'Daftar Seminar',
        categories: [
            {
                name: 'Tiket Reguler',
                detail: 'Perorangan · Tanpa akun peserta',
                price: 'Gratis',
                remaining: '84 kursi tersisa',
            },
            {
                name: 'Sesi Lokakarya',
                detail: 'Perorangan · Termasuk materi',
                price: 'Rp45.000',
                remaining: '16 kursi tersisa',
            },
        ],
    },
    {
        id: 'komunitas',
        kind: 'Komunitas',
        address: 'laripagi.ranavault.com',
        accent: '#FBE180',
        name: 'Lari Pagi Kota 10K',
        meta: 'Komunitas · Klub Lari Akhir Pekan',
        tagline: 'Lari bersama rute pusat kota untuk pelari pemula hingga komunitas.',
        schedule: '14 Feb 2027 · Balai Kota, 06.00 WIB',
        cta: 'Daftar Lari',
        categories: [
            {
                name: 'Kategori 5K Fun Run',
                detail: 'Perorangan · Tiket QR race pack',
                price: 'Rp120.000',
                remaining: '42 slot tersisa',
            },
            {
                name: 'Kategori 10K Open',
                detail: 'Perorangan · Tiket QR race pack',
                price: 'Rp175.000',
                remaining: '19 slot tersisa',
            },
        ],
    },
];

const HERO_CARDS = [
    {
        id: 'lomba' as const,
        tag: 'Lomba',
        title: 'Lomba & Kompetisi Tim',
        desc: 'Gelombang harga otomatis, unggah berkas privat, dan pengumpulan karya terkunci tepat waktu.',
        cta: 'Lihat Contoh Lomba',
        bg: 'bg-[var(--lp-lavender)]',
        Illustration: LombaIllustration,
    },
    {
        id: 'seminar' as const,
        tag: 'Seminar',
        title: 'Seminar & Lokakarya',
        desc: 'Pendaftaran cepat tanpa akun peserta, tautan status email, dan tiket QR siap pindai di hari H.',
        cta: 'Lihat Contoh Seminar',
        bg: 'bg-[var(--lp-mint)]',
        Illustration: SeminarIllustration,
    },
    {
        id: 'komunitas' as const,
        tag: 'Komunitas',
        title: 'Lari & Acara Kampus',
        desc: 'Uang masuk langsung ke rekening atau QRIS panitia tanpa potongan, arsip tetap milik organisasi.',
        cta: 'Lihat Contoh Komunitas',
        bg: 'bg-[var(--lp-yellow)]',
        Illustration: KomunitasIllustration,
    },
];

const STEPS = [
    {
        number: '01',
        color: 'text-[var(--lp-lavender)]',
        title: 'Pasang identitas',
        desc: 'Unggah logo, poster, warna utama, dan pilih alamat subdomain acaramu sendiri.',
    },
    {
        number: '02',
        color: 'text-[var(--lp-mint)]',
        title: 'Atur kategori & form',
        desc: 'Tentukan kuota, gelombang harga otomatis, pertanyaan pendaftaran, serta rulebook.',
    },
    {
        number: '03',
        color: 'text-[var(--lp-yellow)]',
        title: 'Terbitkan',
        desc: 'Bagikan tautan portal ke peserta, verifikasi bukti bayar, dan pindai QR di hari H.',
    },
];

const PLANS = [
    {
        name: 'Gratis',
        price: 'Rp0',
        limit: 'Hingga 200 peserta per event',
        features: [
            'Subdomain, 1 template',
            'Pendaftaran perorangan saja',
            'Dokumen & pengumuman umum',
            'Check-in tiket QR · Potongan 0%',
        ],
        cta: 'Mulai Gratis',
        highlighted: false,
    },
    {
        name: 'Per event',
        price: 'Rp99.000',
        limit: 'Hingga 1.000 peserta per event',
        features: [
            'Subdomain atau domain sendiri',
            'Pendaftaran perorangan & tim',
            'Portal aktif hingga acara selesai, arsip tetap tersimpan',
            'Semua template, font & sponsor',
            'Tanpa label platform · Potongan 0%',
        ],
        cta: 'Buat Event',
        highlighted: true,
    },
    {
        name: 'Organisasi',
        price: 'Rp699.000',
        limit: 'Event tidak dibatasi per tahun',
        features: [
            'Identitas bawaan organisasi',
            'Hingga 1.000 peserta per event',
            'Domain & sertifikat sendiri',
            'Arsip utuh saat ganti pengurus',
        ],
        cta: 'Pilih Tahunan',
        highlighted: false,
    },
];

const FAQS = [
    {
        q: 'Uang pendaftaran masuk ke mana?',
        a: 'Langsung ke rekening atau QRIS penyelenggara. Ranavault tidak menampung dana tiket dan tidak mengambil potongan.',
    },
    {
        q: 'Apakah panitia perlu bisa coding?',
        a: 'Tidak. Susunan portal sudah disiapkan untuk pendaftaran event; panitia tinggal memasang logo, warna, kategori, dan dokumen.',
    },
    {
        q: 'Bisa dipakai untuk acara selain lomba?',
        a: 'Bisa. Mendukung pendaftaran tanpa akun untuk seminar dan lari komunitas, serta akun tim untuk lomba.',
    },
    {
        q: 'Bagaimana cara pembayaran paket dan pengembalian dana?',
        a: 'Pembayaran paket berbayar Ranavault diproses lewat Midtrans (QRIS, transfer virtual account, dan e-wallet). Karena layanan berbentuk digital, paket aktif otomatis segera setelah pembayaran terkonfirmasi. Ketentuan pengembalian dana dapat dibaca pada halaman Kebijakan Pengembalian Dana.',
        link: { href: '/pengembalian', label: 'Lihat Kebijakan Pengembalian Dana' },
    },
];

export default function Welcome() {
    const { props } = usePage<SharedProps>();
    const user = props.auth?.user ?? null;
    const ctaHref = user ? '/dashboard' : '/masuk?tab=daftar';

    const [activeIdx, setActiveIdx] = useState(0);
    const [paused, setPaused] = useState(false);
    const [reducedMotion, setReducedMotion] = useState(false);
    const [openFaq, setOpenFaq] = useState<number | null>(0);

    useEffect(() => {
        const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
        setReducedMotion(mq.matches);
        const onChange = (event: MediaQueryListEvent) => setReducedMotion(event.matches);
        mq.addEventListener('change', onChange);
        return () => mq.removeEventListener('change', onChange);
    }, []);

    useEffect(() => {
        if (paused || reducedMotion) return;
        const timer = window.setInterval(() => {
            setActiveIdx((prev) => (prev + 1) % PORTAL_IDENTITIES.length);
        }, 4000);
        return () => window.clearInterval(timer);
    }, [paused, reducedMotion]);

    const currentIdentity = PORTAL_IDENTITIES[activeIdx];

    const selectShowcase = (id: PortalIdentity['id']) => {
        const idx = PORTAL_IDENTITIES.findIndex((item) => item.id === id);
        if (idx >= 0) {
            setActiveIdx(idx);
            setPaused(true);
        }
        document.getElementById('contoh-portal')?.scrollIntoView({
            behavior: reducedMotion ? 'auto' : 'smooth',
        });
    };

    return (
        <>
            <Head title="Ranavault · Portal pendaftaran untuk event-mu sendiri" />
            <div className="min-h-dvh bg-[var(--lp-bg)] text-[var(--lp-ink)]">
                <LandingNav activePath="/" />

                <main id="beranda">
                    {/* 2. Hero & 3 Signature Pastel Cards */}
                    <section className="mx-auto max-w-[1120px] px-5 pb-20 pt-14 sm:px-6 sm:pt-20 lg:pb-28 lg:pt-24">
                        <div className="mx-auto max-w-[740px] text-center">
                            <h1 className="font-[family-name:var(--font-display)] text-[clamp(44px,6.2vw,68px)] font-normal leading-[1.04] tracking-[-0.02em] text-[var(--lp-ink)]">
                                Portal pendaftaran untuk
                                <br />
                                event-mu sendiri.
                            </h1>
                            <p className="mx-auto mt-5 max-w-[54ch] text-[16px] leading-[1.6] text-[var(--lp-muted)] sm:text-[17px]">
                                Pasang logo, warna, dan alamat acaramu sendiri, lalu kelola kuota,
                                bukti bayar, dokumen, dan check-in QR di satu tempat.
                            </p>
                            <div className="mt-8 flex justify-center">
                                <Link
                                    href={ctaHref}
                                    className="inline-flex min-h-[48px] items-center gap-3 rounded-full bg-[var(--lp-cta-light-bg)] py-1.5 pl-1.5 pr-6 text-[14px] font-medium text-[var(--lp-cta-light-fg)] transition-[opacity,transform] duration-[180ms] ease-[var(--ease-smooth)] hover:opacity-90 active:scale-[0.98]"
                                >
                                    <span className="inline-flex h-9 w-9 items-center justify-center rounded-full bg-[var(--lp-cta-dark-bg)] text-[var(--lp-cta-dark-fg)]">
                                        <PillArrow />
                                    </span>
                                    <span>Buat Event Sekarang</span>
                                </Link>
                            </div>
                        </div>

                        <div className="mt-12 grid grid-cols-1 gap-4 md:grid-cols-2 lg:mt-16 lg:grid-cols-3">
                            {HERO_CARDS.map((card, index) => {
                                const Illustration = card.Illustration;
                                return (
                                    <Reveal key={card.id} delayIndex={index}>
                                        <article
                                            className={`group flex h-full flex-col justify-between rounded-[16px] p-7 text-[var(--lp-ink-pastel)] ${card.bg}`}
                                        >
                                            <div>
                                                <div className="flex items-start justify-between gap-4">
                                                    <Illustration />
                                                    <PlayfulEyes />
                                                </div>

                                                <div className="mt-5">
                                                    <span className="inline-flex items-center rounded-full border border-[var(--lp-ink-pastel)] px-3 py-1 text-[12px] font-medium leading-none">
                                                        {card.tag}
                                                    </span>
                                                    <h2 className="mt-4 font-[family-name:var(--font-display)] text-[30px] font-normal italic leading-[1.1] tracking-[-0.01em] text-[var(--lp-ink-pastel)]">
                                                        {card.title}
                                                    </h2>
                                                    <p className="mt-2.5 text-[15px] leading-[1.55] text-[var(--lp-ink-pastel)]/90">
                                                        {card.desc}
                                                    </p>
                                                </div>
                                            </div>

                                            <div className="mt-8">
                                                <button
                                                    type="button"
                                                    onClick={() => selectShowcase(card.id)}
                                                    className="inline-flex min-h-[46px] items-center gap-3 rounded-full bg-[var(--lp-cta-dark-bg)] py-1.5 pl-1.5 pr-5 text-[14px] font-medium text-[var(--lp-cta-dark-fg)] transition-[opacity,transform] duration-[180ms] ease-[var(--ease-smooth)] hover:opacity-90 active:scale-[0.98]"
                                                >
                                                    <span className="inline-flex h-[34px] w-[34px] items-center justify-center rounded-full bg-[var(--lp-cta-light-bg)] text-[var(--lp-cta-light-fg)]">
                                                        <PillArrow />
                                                    </span>
                                                    <span>{card.cta}</span>
                                                </button>
                                            </div>
                                        </article>
                                    </Reveal>
                                );
                            })}
                        </div>
                    </section>

                    {/* 3. Pratinjau Portal Hidup (Crossfade 800ms / 4 detik) */}
                    <section
                        id="contoh-portal"
                        className="scroll-mt-24 border-t border-[var(--lp-border)] py-20 lg:py-28"
                    >
                        <div className="mx-auto max-w-[1120px] px-5 sm:px-6">
                            <Reveal>
                                <p
                                    className="font-[family-name:var(--font-mono)] text-[12px] font-medium tracking-[0.06em] transition-colors duration-[800ms]"
                                    style={{ color: currentIdentity.accent }}
                                >
                                    SATU SISTEM, IDENTITAS SENDIRI
                                </p>
                                <h2 className="mt-3 max-w-[20ch] font-[family-name:var(--font-display)] text-[clamp(34px,4.6vw,50px)] font-normal leading-[1.08] tracking-[-0.02em] text-[var(--lp-ink)]">
                                    Setiap event tampil dengan alamat dan warna sendiri.
                                </h2>
                            </Reveal>

                            <div className="mt-10 overflow-hidden rounded-[16px] border border-[var(--lp-border-soft)] bg-[var(--lp-surface)]">
                                {/* Browser chrome */}
                                <div className="flex items-center justify-between gap-4 border-b border-[var(--lp-border)] px-4 py-3.5 sm:px-6">
                                    <div className="flex items-center gap-2" aria-hidden="true">
                                        <span className="h-2.5 w-2.5 rounded-full bg-[#2F323B]" />
                                        <span className="h-2.5 w-2.5 rounded-full bg-[#2F323B]" />
                                        <span className="h-2.5 w-2.5 rounded-full bg-[#2F323B]" />
                                    </div>
                                    <div className="relative grid min-w-0 flex-1 max-w-[280px] place-items-center rounded-md border border-[var(--lp-border)] bg-[var(--lp-bg)] px-3 py-1.5 text-center">
                                        {PORTAL_IDENTITIES.map((item, idx) => (
                                            <span
                                                key={item.id}
                                                aria-hidden={idx !== activeIdx}
                                                className={`col-start-1 row-start-1 truncate font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-muted)] transition-opacity duration-[800ms] ease-[var(--ease-smooth)] motion-reduce:transition-none ${
                                                    idx === activeIdx ? 'opacity-100' : 'opacity-0'
                                                }`}
                                            >
                                                {item.address}
                                            </span>
                                        ))}
                                    </div>
                                    <span className="hidden text-[12px] text-[var(--lp-nav-muted)] sm:inline">
                                        Contoh portal
                                    </span>
                                </div>

                                {/* Crossfading Portal Interior */}
                                <div className="relative grid">
                                    {PORTAL_IDENTITIES.map((item, idx) => {
                                        const isActive = idx === activeIdx;
                                        return (
                                            <div
                                                key={item.id}
                                                aria-hidden={!isActive}
                                                className={`col-start-1 row-start-1 transition-opacity duration-[800ms] ease-[var(--ease-smooth)] motion-reduce:transition-none ${
                                                    isActive
                                                        ? 'pointer-events-auto opacity-100'
                                                        : 'pointer-events-none opacity-0'
                                                }`}
                                            >
                                                <div className="flex flex-wrap items-center justify-between gap-4 border-b border-[var(--lp-border)] px-5 py-4 sm:px-8">
                                                    <div className="flex min-w-0 items-center gap-3">
                                                        <span
                                                            className="h-6 w-6 shrink-0 rounded-[6px]"
                                                            style={{ backgroundColor: item.accent }}
                                                            aria-hidden="true"
                                                        />
                                                        <span className="truncate text-[16px] font-semibold text-[var(--lp-ink)]">
                                                            {item.name}
                                                        </span>
                                                    </div>
                                                    <div className="hidden items-center gap-6 text-[14px] text-[var(--lp-muted)] md:flex">
                                                        <span>Kategori</span>
                                                        <span>Linimasa</span>
                                                        <span>Dokumen</span>
                                                    </div>
                                                    <span
                                                        className="inline-flex h-9 shrink-0 items-center rounded-[8px] px-4 text-[13px] font-medium text-[var(--lp-ink-pastel)]"
                                                        style={{ backgroundColor: item.accent }}
                                                    >
                                                        {item.cta}
                                                    </span>
                                                </div>

                                                <div className="grid gap-8 p-5 sm:p-8 lg:grid-cols-[1.05fr_1fr] lg:items-center">
                                                    <div className="min-w-0">
                                                        <span
                                                            className="inline-flex rounded-full border px-3 py-1 text-[12px] font-medium"
                                                            style={{
                                                                borderColor: item.accent,
                                                                color: item.accent,
                                                            }}
                                                        >
                                                            {item.meta}
                                                        </span>
                                                        <h3 className="mt-4 font-[family-name:var(--font-display)] text-[34px] font-normal leading-[1.08] tracking-[-0.015em] text-[var(--lp-ink)]">
                                                            {item.name}
                                                        </h3>
                                                        <p className="mt-2.5 max-w-[46ch] text-[15px] leading-[1.6] text-[var(--lp-muted)]">
                                                            {item.tagline}
                                                        </p>
                                                        <p className="mt-4 font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-nav-muted)]">
                                                            {item.schedule}
                                                        </p>
                                                    </div>

                                                    <div className="space-y-3">
                                                        {item.categories.map((cat) => (
                                                            <div
                                                                key={cat.name}
                                                                className="flex flex-wrap items-center justify-between gap-3 rounded-[12px] border border-[var(--lp-border-soft)] bg-[var(--lp-bg)] px-4 py-4"
                                                            >
                                                                <div className="min-w-0">
                                                                    <p className="text-[14px] font-semibold text-[var(--lp-ink)]">
                                                                        {cat.name}
                                                                    </p>
                                                                    <p className="mt-1 text-[12px] text-[var(--lp-muted)]">
                                                                        {cat.detail}
                                                                    </p>
                                                                </div>
                                                                <div className="shrink-0 text-right">
                                                                    <p
                                                                        className="font-[family-name:var(--font-mono)] text-[14px] font-medium"
                                                                        style={{ color: item.accent }}
                                                                    >
                                                                        {cat.price}
                                                                    </p>
                                                                    <p className="mt-1 text-[12px] text-[var(--lp-muted)]">
                                                                        {cat.remaining}
                                                                    </p>
                                                                </div>
                                                            </div>
                                                        ))}
                                                    </div>
                                                </div>
                                            </div>
                                        );
                                    })}
                                </div>
                            </div>

                            <div className="mt-5 flex flex-wrap items-center justify-between gap-4">
                                <p className="text-[14px] text-[var(--lp-muted)]">
                                    Identitas aktif (otomatis berganti tiap 4 detik):{' '}
                                    <span className="font-medium text-[var(--lp-ink)]">
                                        {currentIdentity.kind}
                                    </span>
                                </p>

                                <div className="flex items-center gap-2">
                                    <div
                                        className="flex items-center"
                                        role="group"
                                        aria-label="Pilih identitas portal"
                                    >
                                        {PORTAL_IDENTITIES.map((item, idx) => {
                                            const active = idx === activeIdx;
                                            return (
                                                <button
                                                    key={item.id}
                                                    type="button"
                                                    onClick={() => setActiveIdx(idx)}
                                                    aria-pressed={active}
                                                    aria-label={`Tampilkan contoh ${item.kind}: ${item.name}`}
                                                    className="inline-flex h-11 w-11 items-center justify-center rounded-full transition-colors duration-[180ms] hover:bg-[var(--lp-surface)]"
                                                >
                                                    <span
                                                        className={`block h-2 rounded-full transition-all duration-300 ${
                                                            active
                                                                ? 'w-6'
                                                                : 'w-2 bg-[#4A4E5A]'
                                                        }`}
                                                        style={
                                                            active
                                                                ? { backgroundColor: item.accent }
                                                                : undefined
                                                        }
                                                    />
                                                </button>
                                            );
                                        })}
                                    </div>

                                    <button
                                        type="button"
                                        onClick={() => setPaused((prev) => !prev)}
                                        aria-pressed={paused}
                                        className="inline-flex min-h-[44px] items-center rounded-full border border-[var(--lp-border-soft)] bg-[var(--lp-surface)] px-4 text-[14px] font-medium text-[var(--lp-ink)] transition-colors duration-[180ms] hover:bg-[var(--lp-nav-active)]"
                                    >
                                        {paused ? 'Lanjut' : 'Jeda'}
                                    </button>
                                </div>
                            </div>
                        </div>
                    </section>

                    {/* 4. Dua Sisi */}
                    <section
                        id="dua-sisi"
                        className="scroll-mt-24 border-t border-[var(--lp-border)] py-20 lg:py-28"
                    >
                        <div className="mx-auto max-w-[1120px] px-5 sm:px-6">
                            <Reveal>
                                <p className="font-[family-name:var(--font-mono)] text-[12px] font-medium tracking-[0.06em] text-[var(--lp-mint)]">
                                    DUA SISI
                                </p>
                                <h2 className="mt-3 max-w-[22ch] font-[family-name:var(--font-display)] text-[clamp(34px,4.6vw,50px)] font-normal leading-[1.08] tracking-[-0.02em] text-[var(--lp-ink)]">
                                    Rumah bagi peserta. Ruang kendali bagi panitia.
                                </h2>
                            </Reveal>

                            <div className="mt-12 grid grid-cols-1 gap-6 lg:grid-cols-2">
                                <Reveal delayIndex={0}>
                                    <div className="flex h-full min-w-0 flex-col justify-between rounded-[16px] border border-[var(--lp-border-soft)] bg-[var(--lp-surface)] p-6 sm:p-8">
                                        <div>
                                            <p className="font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-lavender)]">
                                                Dilihat peserta
                                            </p>
                                            <h3 className="mt-2 font-[family-name:var(--font-display)] text-[32px] font-normal leading-[1.1] text-[var(--lp-ink)]">
                                                Portal pendaftaran acaramu
                                            </h3>
                                            <p className="mt-3 max-w-[48ch] text-[15px] leading-[1.6] text-[var(--lp-muted)]">
                                                Peserta mendaftar di alamat acaramu tanpa melihat
                                                daftar event lain. Semua jadwal, rulebook, dan tiket
                                                QR berada di satu tempat.
                                            </p>
                                        </div>

                                        <div className="mt-8 rounded-[12px] border border-[var(--lp-border)] bg-[var(--lp-bg)] p-4 sm:p-5">
                                            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--lp-border)] pb-3">
                                                <span className="min-w-0 truncate font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-muted)]">
                                                    arkadia.ranavault.com
                                                </span>
                                                <span className="shrink-0 font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-mint)]">
                                                    HTTPS aktif
                                                </span>
                                            </div>
                                            <dl className="mt-4 space-y-3 text-[14px]">
                                                <div className="flex items-center justify-between gap-3">
                                                    <dt className="text-[var(--lp-ink)]">
                                                        Tenggat &amp; gelombang
                                                    </dt>
                                                    <dd className="font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-muted)]">
                                                        Tersinkron
                                                    </dd>
                                                </div>
                                                <div className="flex items-center justify-between gap-3">
                                                    <dt className="text-[var(--lp-ink)]">
                                                        Rulebook &amp; dokumen
                                                    </dt>
                                                    <dd className="font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-muted)]">
                                                        Berversi PDF
                                                    </dd>
                                                </div>
                                            </dl>
                                        </div>
                                    </div>
                                </Reveal>

                                <Reveal delayIndex={1}>
                                    <div className="flex h-full min-w-0 flex-col justify-between rounded-[16px] border border-[var(--lp-border-soft)] bg-[var(--lp-surface)] p-6 sm:p-8">
                                        <div>
                                            <p className="font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-yellow)]">
                                                Dipakai panitia
                                            </p>
                                            <h3 className="mt-2 font-[family-name:var(--font-display)] text-[32px] font-normal leading-[1.1] text-[var(--lp-ink)]">
                                                Dashboard khusus event
                                            </h3>
                                            <p className="mt-3 max-w-[48ch] text-[15px] leading-[1.6] text-[var(--lp-muted)]">
                                                Kelola kategori, gelombang harga, verifikasi bukti
                                                bayar privat, dan pemindaian QR hari H bersama tim
                                                panitia dengan peran terpisah.
                                            </p>
                                        </div>

                                        <div className="mt-8 rounded-[12px] border border-[var(--lp-border)] bg-[var(--lp-bg)] p-4 sm:p-5">
                                            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--lp-border)] pb-3">
                                                <span className="min-w-0 truncate font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-muted)]">
                                                    ranavault.com/dashboard
                                                </span>
                                                <span className="shrink-0 font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-mint)]">
                                                    Terbit
                                                </span>
                                            </div>
                                            <dl className="mt-4 space-y-3 text-[14px]">
                                                <div className="flex items-center justify-between gap-3">
                                                    <dt className="text-[var(--lp-ink)]">
                                                        Bukti bayar menunggu
                                                    </dt>
                                                    <dd className="font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-yellow)]">
                                                        6 berkas
                                                    </dd>
                                                </div>
                                                <div className="flex items-center justify-between gap-3">
                                                    <dt className="text-[var(--lp-ink)]">
                                                        Kuota tim terisi
                                                    </dt>
                                                    <dd className="font-[family-name:var(--font-mono)] text-[12px] text-[var(--lp-ink)]">
                                                        74 / 120 tim
                                                    </dd>
                                                </div>
                                            </dl>
                                        </div>
                                    </div>
                                </Reveal>
                            </div>
                        </div>
                    </section>

                    {/* 5. Tiga Langkah */}
                    <section
                        id="cara-kerja"
                        className="scroll-mt-24 border-t border-[var(--lp-border)] py-20 lg:py-28"
                    >
                        <div className="mx-auto max-w-[1120px] px-5 sm:px-6">
                            <Reveal>
                                <h2 className="max-w-[18ch] font-[family-name:var(--font-display)] text-[clamp(34px,4.6vw,50px)] font-normal leading-[1.08] tracking-[-0.02em] text-[var(--lp-ink)]">
                                    Dari draf hingga siap menerima pendaftar.
                                </h2>
                            </Reveal>

                            <ol className="mt-12 grid grid-cols-1 gap-8 md:grid-cols-3 lg:gap-12">
                                {STEPS.map((step, idx) => (
                                    <li key={step.number}>
                                        <Reveal delayIndex={idx}>
                                            <div className="border-t border-[var(--lp-border-soft)] pt-6">
                                                <span
                                                    className={`font-[family-name:var(--font-display)] text-[44px] leading-none ${step.color}`}
                                                >
                                                    {step.number}
                                                </span>
                                                <h3 className="mt-4 text-[20px] font-semibold tracking-[-0.015em] text-[var(--lp-ink)]">
                                                    {step.title}
                                                </h3>
                                                <p className="mt-2.5 max-w-[34ch] text-[15px] leading-[1.6] text-[var(--lp-muted)]">
                                                    {step.desc}
                                                </p>
                                            </div>
                                        </Reveal>
                                    </li>
                                ))}
                            </ol>
                        </div>
                    </section>

                    {/* 6. Harga */}
                    <section
                        id="harga"
                        className="scroll-mt-24 border-t border-[var(--lp-border)] py-20 lg:py-28"
                    >
                        <div className="mx-auto max-w-[1120px] px-5 sm:px-6">
                            <Reveal>
                                <p className="font-[family-name:var(--font-mono)] text-[12px] font-medium tracking-[0.06em] text-[var(--lp-yellow)]">
                                    HARGA
                                </p>
                                <h2 className="mt-3 font-[family-name:var(--font-display)] text-[clamp(34px,4.6vw,50px)] font-normal leading-[1.08] tracking-[-0.02em] text-[var(--lp-ink)]">
                                    Harga jelas, tanpa potongan uang pendaftaran.
                                </h2>
                                <p className="mt-3 max-w-[60ch] text-[16px] leading-[1.6] text-[var(--lp-muted)]">
                                    Coba seluruh fitur gratis selama berstatus draf. Pembayaran
                                    paket adalah biaya layanan perangkat lunak (aktif otomatis
                                    setelah pembayaran terkonfirmasi), bukan penampungan dana tiket
                                    peserta.
                                </p>
                            </Reveal>

                            <div className="mt-12 grid grid-cols-1 gap-4 lg:grid-cols-3">
                                {PLANS.map((plan, idx) => (
                                    <Reveal key={plan.name} delayIndex={idx}>
                                        <div
                                            className={`flex h-full flex-col justify-between rounded-[16px] p-7 ${
                                                plan.highlighted
                                                    ? 'bg-[var(--lp-lavender)] text-[var(--lp-ink-pastel)]'
                                                    : 'border border-[var(--lp-border-soft)] bg-[var(--lp-surface)] text-[var(--lp-ink)]'
                                            }`}
                                        >
                                            <div>
                                                <p
                                                    className={`text-[14px] font-medium ${
                                                        plan.highlighted
                                                            ? 'text-[var(--lp-ink-pastel)]'
                                                            : 'text-[var(--lp-muted)]'
                                                    }`}
                                                >
                                                    {plan.name}
                                                </p>
                                                <p className="mt-2 font-[family-name:var(--font-display)] text-[48px] font-normal leading-none tracking-[-0.02em]">
                                                    {plan.price}
                                                </p>
                                                <p className="mt-3 text-[14px] font-medium">
                                                    {plan.limit}
                                                </p>
                                                <ul
                                                    className={`mt-6 space-y-2.5 border-t pt-6 text-[14px] leading-[1.55] ${
                                                        plan.highlighted
                                                            ? 'border-[var(--lp-lavender-divider)] text-[var(--lp-ink-pastel)]/90'
                                                            : 'border-[var(--lp-border-soft)] text-[var(--lp-muted)]'
                                                    }`}
                                                >
                                                    {plan.features.map((feat) => (
                                                        <li key={feat}>· {feat}</li>
                                                    ))}
                                                </ul>
                                            </div>

                                            <div className="mt-8">
                                                <Link
                                                    href={ctaHref}
                                                    className={`inline-flex min-h-[44px] items-center gap-3 rounded-full py-1.5 pl-1.5 pr-5 text-[14px] font-medium transition-[opacity,transform] duration-[180ms] ease-[var(--ease-smooth)] hover:opacity-90 active:scale-[0.98] ${
                                                        plan.highlighted
                                                            ? 'bg-[var(--lp-cta-dark-bg)] text-[var(--lp-cta-dark-fg)]'
                                                            : 'bg-[var(--lp-cta-light-bg)] text-[var(--lp-cta-light-fg)]'
                                                    }`}
                                                >
                                                    <span
                                                        className={`inline-flex h-8 w-8 items-center justify-center rounded-full ${
                                                            plan.highlighted
                                                                ? 'bg-[var(--lp-cta-light-bg)] text-[var(--lp-cta-light-fg)]'
                                                                : 'bg-[var(--lp-cta-dark-bg)] text-[var(--lp-cta-dark-fg)]'
                                                        }`}
                                                    >
                                                        <PillArrow />
                                                    </span>
                                                    <span>{plan.cta}</span>
                                                </Link>
                                            </div>
                                        </div>
                                    </Reveal>
                                ))}
                            </div>
                        </div>
                    </section>

                    {/* 7. Tanya Jawab */}
                    <section
                        id="tanya-jawab"
                        className="scroll-mt-24 border-t border-[var(--lp-border)] py-20 lg:py-28"
                    >
                        <div className="mx-auto grid max-w-[1120px] grid-cols-1 gap-10 px-5 sm:px-6 lg:grid-cols-[0.8fr_1.2fr] lg:gap-16">
                            <Reveal>
                                <h2 className="max-w-[14ch] font-[family-name:var(--font-display)] text-[clamp(34px,4.4vw,46px)] font-normal leading-[1.08] tracking-[-0.02em] text-[var(--lp-ink)]">
                                    Pertanyaan yang sering ditanyakan.
                                </h2>
                            </Reveal>

                            <div className="divide-y divide-[var(--lp-border)] border-y border-[var(--lp-border)]">
                                {FAQS.map((item, idx) => {
                                    const isOpen = openFaq === idx;
                                    return (
                                        <div key={item.q}>
                                            <button
                                                type="button"
                                                onClick={() => setOpenFaq(isOpen ? null : idx)}
                                                aria-expanded={isOpen}
                                                className="flex min-h-[60px] w-full items-center justify-between gap-4 py-5 text-left text-[17px] font-medium text-[var(--lp-ink)] transition-colors duration-[180ms] hover:text-[var(--lp-lavender)]"
                                            >
                                                <span>{item.q}</span>
                                                <span
                                                    aria-hidden="true"
                                                    className="shrink-0 font-[family-name:var(--font-mono)] text-[18px] text-[var(--lp-muted)]"
                                                >
                                                    {isOpen ? '-' : '+'}
                                                </span>
                                            </button>
                                            {isOpen ? (
                                                <div className="pb-6 pr-8 text-[15px] leading-[1.6] text-[var(--lp-muted)]">
                                                    <p>{item.a}</p>
                                                    {item.link ? (
                                                        <Link
                                                            href={item.link.href}
                                                            className="mt-2 inline-flex min-h-[44px] items-center font-medium text-[var(--lp-ink)] underline underline-offset-4 transition-colors duration-[180ms] hover:text-[var(--lp-lavender)]"
                                                        >
                                                            {item.link.label}
                                                        </Link>
                                                    ) : null}
                                                </div>
                                            ) : null}
                                        </div>
                                    );
                                })}
                            </div>
                        </div>
                    </section>

                    {/* 8. Ajakan Penutup */}
                    <section className="mx-auto max-w-[1120px] px-5 pb-20 sm:px-6 lg:pb-24">
                        <Reveal>
                            <div className="rounded-[20px] border border-[var(--lp-border-soft)] bg-[var(--lp-surface)] px-6 py-16 text-center sm:px-10 sm:py-20">
                                <h2 className="mx-auto max-w-[18ch] font-[family-name:var(--font-display)] text-[clamp(36px,5vw,56px)] font-normal leading-[1.06] tracking-[-0.02em] text-[var(--lp-ink)]">
                                    Siapkan portal untuk event berikutnya.
                                </h2>
                                <p className="mx-auto mt-4 max-w-[54ch] text-[16px] leading-[1.6] text-[var(--lp-muted)]">
                                    Mulai dari draf gratis, pratinjau di layar HP, dan terbitkan
                                    ketika panitia siap.
                                </p>
                                <div className="mt-8 flex justify-center">
                                    <Link
                                        href={ctaHref}
                                        className="inline-flex min-h-[48px] items-center gap-3 rounded-full bg-[var(--lp-cta-light-bg)] py-1.5 pl-1.5 pr-6 text-[14px] font-medium text-[var(--lp-cta-light-fg)] transition-[opacity,transform] duration-[180ms] ease-[var(--ease-smooth)] hover:opacity-90 active:scale-[0.98]"
                                    >
                                        <span className="inline-flex h-9 w-9 items-center justify-center rounded-full bg-[var(--lp-cta-dark-bg)] text-[var(--lp-cta-dark-fg)]">
                                            <PillArrow />
                                        </span>
                                        <span>Buat Event Sekarang</span>
                                    </Link>
                                </div>
                            </div>
                        </Reveal>
                    </section>
                </main>

                <LandingFooter />
            </div>
        </>
    );
}
