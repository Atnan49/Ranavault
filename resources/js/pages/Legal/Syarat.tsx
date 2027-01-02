import { Head, Link } from '@inertiajs/react';
import LandingFooter from '../../components/landing/LandingFooter';
import LandingNav from '../../components/landing/LandingNav';

const SECTIONS = [
    {
        id: 'identitas',
        title: 'Identitas penyedia layanan',
        body: 'Ranavault (https://ranavault.com) adalah layanan perangkat lunak berbasis web yang dikelola oleh Atnan Septian Wijanarko. Alamat usaha: Dusun Teluk, RT 02/RW 03, Desa Sambirejo, Kec. Mantingan, Kab. Ngawi, Jawa Timur 63257. Kontak resmi: support@ranavault.com dan +62 823-2398-7559.',
    },
    {
        id: 'layanan',
        title: 'Yang kami sediakan',
        body: 'Portal pendaftaran, dashboard panitia, dan check-in QR. Isi event, harga, dan pelaksanaannya menjadi tanggung jawab penyelenggara.',
    },
    {
        id: 'paket-aktivasi',
        title: 'Paket layanan & aktivasi digital',
        body: 'Ranavault menyediakan tiga paket dalam mata uang Rupiah: Gratis (Rp0, hingga 200 peserta per event), Per event (Rp99.000, hingga 1.000 peserta per event), dan Organisasi (Rp699.000 per tahun, event tidak dibatasi). Transaksi di ranavault.com hanya merupakan pembayaran biaya layanan perangkat lunak Ranavault, bukan penampungan dana tiket peserta. Seluruh layanan bersifat digital tanpa pengiriman fisik dan aktif otomatis segera setelah pembayaran terkonfirmasi.',
    },
    {
        id: 'pengembalian',
        title: 'Pembatalan & pengembalian dana paket',
        body: 'Pengajuan pembatalan atau pengembalian dana paket berbayar berlaku untuk kondisi tertentu seperti pembayaran ganda, gangguan sistem terverifikasi, atau pembatalan sebelum portal diterbitkan. Ketentuan lengkap tersedia pada halaman Kebijakan Pengembalian Dana.',
        link: { href: '/pengembalian', label: 'Baca Kebijakan Pengembalian Dana' },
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
                                        {item.link ? (
                                            <Link
                                                href={item.link.href}
                                                className="mt-2 inline-flex min-h-[44px] items-center text-[15px] font-medium text-[var(--lp-ink)] underline underline-offset-4 transition-colors duration-[180ms] hover:text-[var(--lp-lavender)]"
                                            >
                                                {item.link.label}
                                            </Link>
                                        ) : null}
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
