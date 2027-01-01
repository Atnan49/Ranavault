import { Head } from '@inertiajs/react';
import LandingFooter from '../../components/landing/LandingFooter';
import LandingNav from '../../components/landing/LandingNav';

const SECTIONS = [
    {
        id: 'layanan',
        title: 'Yang kami sediakan',
        body: 'Portal pendaftaran, dashboard panitia, dan check-in QR. Isi event, harga, dan pelaksanaannya menjadi tanggung jawab penyelenggara.',
    },
    {
        id: 'pembayaran',
        title: 'Pembayaran peserta',
        body: 'Peserta membayar langsung ke rekening atau QRIS penyelenggara. Ranavault tidak menampung dan tidak memotong uang pendaftaran. Pengembalian dana peserta diurus penyelenggara.',
    },
    {
        id: 'larangan',
        title: 'Yang dilarang',
        body: 'Event fiktif, penyamaran sebagai lembaga lain, permintaan kata sandi, PIN, OTP, atau nomor kartu, serta pemakaian logo tanpa izin.',
    },
    {
        id: 'laporan',
        title: 'Event yang dilaporkan',
        body: 'Setiap portal memiliki tombol lapor. Kami dapat menurunkan event atau memblokir akun yang terbukti melanggar.',
    },
    {
        id: 'kepemilikan',
        title: 'Kepemilikan data',
        body: 'Data event dimiliki organisasi, bukan akun pribadi. Kepemilikan dapat dipindahkan saat pengurus berganti.',
    },
];

export default function Syarat() {
    return (
        <>
            <Head title="Syarat layanan · Ranavault" />
            <div className="flex min-h-dvh flex-col bg-[var(--lp-bg)] text-[var(--lp-ink)]">
                <LandingNav activePath="/syarat" />

                <main className="mx-auto w-full max-w-[1120px] flex-1 px-5 py-16 sm:px-6 sm:py-20">
                    <div className="grid grid-cols-1 gap-10 lg:grid-cols-[240px_1fr] lg:gap-16">
                        <aside aria-label="Daftar isi syarat layanan" className="lg:sticky lg:top-28 lg:self-start">
                            <p className="text-[13px] font-medium text-[var(--lp-muted)]">
                                Isi halaman
                            </p>
                            <ul className="mt-3 space-y-1 text-[14px]">
                                {SECTIONS.map((item) => (
                                    <li key={item.id}>
                                        <a
                                            href={`#${item.id}`}
                                            className="inline-flex min-h-[44px] items-center text-[var(--lp-nav-muted)] transition-colors duration-[180ms] hover:text-[var(--lp-ink)]"
                                        >
                                            {item.title}
                                        </a>
                                    </li>
                                ))}
                            </ul>
                        </aside>

                        <article className="max-w-[65ch]">
                            <h1 className="font-[family-name:var(--font-display)] text-[clamp(40px,5vw,56px)] font-normal leading-[1.06] tracking-[-0.02em] text-[var(--lp-ink)]">
                                Syarat layanan
                            </h1>
                            <p className="mt-4 text-[17px] leading-[1.6] text-[var(--lp-muted)]">
                                Dengan membuat event di Ranavault, Anda menyetujui aturan berikut.
                            </p>

                            <div className="mt-12 space-y-10 border-t border-[var(--lp-border)] pt-10">
                                {SECTIONS.map((item) => (
                                    <section key={item.id} id={item.id} className="scroll-mt-28">
                                        <h2 className="text-[20px] font-semibold tracking-[-0.015em] text-[var(--lp-ink)]">
                                            {item.title}
                                        </h2>
                                        <p className="mt-2.5 text-[16px] leading-[1.65] text-[var(--lp-muted)]">
                                            {item.body}
                                        </p>
                                    </section>
                                ))}
                            </div>
                        </article>
                    </div>
                </main>

                <LandingFooter />
            </div>
        </>
    );
}
