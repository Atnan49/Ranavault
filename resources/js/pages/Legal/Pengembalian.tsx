import { Head } from '@inertiajs/react';
import LandingFooter from '../../components/landing/LandingFooter';
import LandingNav from '../../components/landing/LandingNav';

const SECTIONS = [
    {
        id: 'ruang-lingkup',
        title: 'Ruang lingkup kebijakan',
        body: 'Kebijakan ini berlaku khusus untuk pembelian paket layanan perangkat lunak Ranavault (Per event Rp99.000 dan Organisasi Rp699.000 per tahun). Pengembalian dana tiket atau biaya pendaftaran peserta event sepenuhnya menjadi tanggung jawab penyelenggara event terkait.',
    },
    {
        id: 'aktivasi',
        title: 'Aktivasi layanan digital',
        body: 'Ranavault menyediakan layanan digital berbasis web tanpa pengiriman barang fisik. Akses paket berbayar aktif secara otomatis di dashboard panitia segera setelah pembayaran terkonfirmasi oleh sistem.',
    },
    {
        id: 'syarat-pengembalian',
        title: 'Kondisi yang dapat diajukan',
        body: 'Pengembalian dana paket dapat diajukan apabila terjadi pembayaran ganda pada transaksi yang sama, gangguan teknis terverifikasi dari sistem Ranavault yang menghambat penerbitan portal lebih dari 2x24 jam sejak laporan diterima, atau pembatalan sebelum portal event diterbitkan paling lambat 7 hari kalender sejak tanggal pembayaran.',
    },
    {
        id: 'pengecualian',
        title: 'Kondisi tidak dapat dikembalikan',
        body: 'Pembayaran tidak dapat dikembalikan apabila portal event pada paket tersebut sudah diterbitkan dan telah menerima pendaftar, atau apabila akun maupun event dihentikan karena pelanggaran Syarat Layanan.',
    },
    {
        id: 'prosedur',
        title: 'Cara pengajuan & waktu proses',
        body: 'Kirim pengajuan ke finance@ranavault.com atau support@ranavault.com (atau hubungi +62 878-3874-8563) dengan menyertakan nomor transaksi, email akun panitia, serta alasan pengajuan. Tim kami memverifikasi laporan maksimal 3 hari kerja, dan dana yang disetujui dikembalikan ke rekening atau metode pembayaran asal dalam 3 hingga 7 hari kerja.',
    },
];

export default function Pengembalian() {
    return (
        <>
            <Head title="Kebijakan pengembalian dana · Ranavault" />
            <div className="flex min-h-dvh flex-col bg-[var(--lp-bg)] text-[var(--lp-ink)]">
                <LandingNav activePath="/pengembalian" />

                <main className="mx-auto w-full max-w-[1120px] flex-1 px-5 py-16 sm:px-6 sm:py-20">
                    <div className="grid grid-cols-1 gap-10 lg:grid-cols-[240px_1fr] lg:gap-16">
                        <aside aria-label="Daftar isi kebijakan pengembalian dana" className="lg:sticky lg:top-28 lg:self-start">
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
                                Kebijakan pengembalian dana
                            </h1>
                            <p className="mt-4 text-[17px] leading-[1.6] text-[var(--lp-muted)]">
                                Ketentuan aktivasi layanan digital, pembatalan, dan pengembalian
                                dana untuk paket berbayar Ranavault.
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
