import { Head } from '@inertiajs/react';
import LandingFooter from '../../components/landing/LandingFooter';
import LandingNav from '../../components/landing/LandingNav';

const SECTIONS = [
    {
        id: 'data',
        title: 'Data yang disimpan',
        body: 'Data akun panitia, jawaban formulir, berkas persyaratan, bukti bayar, karya, dan catatan check-in.',
    },
    {
        id: 'akses',
        title: 'Siapa yang bisa melihat',
        body: 'Hanya panitia event tersebut sesuai perannya. Bukti bayar dan berkas disimpan privat dan dibuka lewat tautan sementara.',
    },
    {
        id: 'retensi',
        title: 'Berapa lama disimpan',
        body: 'Berkas unggahan dihapus otomatis 90 hari setelah event selesai, kecuali penyelenggara mengubahnya.',
    },
    {
        id: 'anak',
        title: 'Peserta di bawah umur',
        body: 'Lomba yang melibatkan anak wajib menyertakan persetujuan orang tua atau wali.',
    },
    {
        id: 'hapus',
        title: 'Menghapus data',
        body: 'Peserta dapat meminta penghapusan kepada penyelenggara. Panitia dapat menghapus akun dari halaman Akun Saya.',
    },
    {
        id: 'pembayaran-paket',
        title: 'Pemrosesan pembayaran paket',
        body: 'Pembayaran paket berbayar Ranavault diproses melalui penyedia gerbang pembayaran resmi (Midtrans). Ranavault tidak menyimpan nomor kartu, kode CVV, maupun PIN pembayaran pengguna.',
    },
    {
        id: 'kebocoran',
        title: 'Bila terjadi kebocoran',
        body: 'Pihak yang terdampak diberi tahu paling lambat 3x24 jam.',
    },
    {
        id: 'kontak-privasi',
        title: 'Kontak pengelola data',
        body: 'Pertanyaan atau permintaan terkait data pribadi dapat dikirim ke support@ranavault.com, melalui telepon/WhatsApp +62 878-3874-8563, atau alamat usaha Dusun Teluk, RT 02/RW 03, Desa Sambirejo, Kec. Mantingan, Kab. Ngawi, Jawa Timur 63257.',
    },
];

export default function Privasi() {
    return (
        <>
            <Head title="Kebijakan privasi · Ranavault" />
            <div className="flex min-h-dvh flex-col bg-[var(--lp-bg)] text-[var(--lp-ink)]">
                <LandingNav activePath="/privasi" />

                <main className="mx-auto w-full max-w-[1120px] flex-1 px-5 py-16 sm:px-6 sm:py-20">
                    <div className="grid grid-cols-1 gap-10 lg:grid-cols-[240px_1fr] lg:gap-16">
                        <aside aria-label="Daftar isi kebijakan privasi" className="lg:sticky lg:top-28 lg:self-start">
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
                                Kebijakan privasi
                            </h1>
                            <p className="mt-4 text-[17px] leading-[1.6] text-[var(--lp-muted)]">
                                Penyelenggara menentukan data yang diminta. Ranavault memprosesnya
                                untuk menjalankan pendaftaran.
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
