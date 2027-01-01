import type { CategoryRecord, EventBrandingRecord } from '../../layouts/EventLayout';

interface MobilePortalPreviewProps {
    judul: string;
    subdomain: string;
    portalBase: string;
    deskripsi?: string | null;
    jadwal?: string | null;
    lokasi?: string | null;
    branding: EventBrandingRecord;
    categories: CategoryRecord[];
}

const FONT_STACK: Record<string, string> = {
    inter: "'Inter', system-ui, sans-serif",
    geist: "'Geist', 'Inter', system-ui, sans-serif",
    instrument_serif: "'Instrument Serif', Georgia, serif",
};

const SURFACE_BY_TEMPLATE: Record<string, string> = {
    lomba: '#F6F7F8',
    seminar: '#FFFFFF',
    komunitas: '#F8F6F1',
};

function contrastText(hex: string): string {
    const clean = hex.trim();
    if (clean.length !== 7 || !clean.startsWith('#')) return '#FFFFFF';
    const r = Number.parseInt(clean.slice(1, 3), 16) / 255;
    const g = Number.parseInt(clean.slice(3, 5), 16) / 255;
    const b = Number.parseInt(clean.slice(5, 7), 16) / 255;
    const lin = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    const lum = 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
    const whiteRatio = (1 + 0.05) / (lum + 0.05);
    const darkRatio = (lum + 0.05) / (0.008 + 0.05);
    return whiteRatio >= darkRatio ? '#FFFFFF' : '#15171A';
}

function formatRupiah(amount: number): string {
    if (amount <= 0) return 'Gratis';
    return `Rp${amount.toLocaleString('id-ID')}`;
}

export default function MobilePortalPreview({
    judul,
    subdomain,
    portalBase,
    deskripsi,
    jadwal,
    lokasi,
    branding,
    categories,
}: MobilePortalPreviewProps) {
    const accent = /^#[0-9a-fA-F]{6}$/.test(branding.warna_utama)
        ? branding.warna_utama
        : '#2F5BD8';
    const onAccent = contrastText(accent);
    const surface = SURFACE_BY_TEMPLATE[branding.template_slug] ?? '#F6F7F8';
    const fontFamily = FONT_STACK[branding.font_pasangan] ?? FONT_STACK.inter;
    const activeCats = categories.filter((c) => !c.diarsipkan_pada);

    return (
        <aside aria-label="Pratinjau HP portal event" className="w-full">
            <p className="mb-2 text-[12px] font-medium uppercase tracking-wide text-[var(--ink-muted)]">
                Pratinjau HP
            </p>
            <div className="mx-auto w-full max-w-[320px] overflow-hidden rounded-[24px] border border-[var(--line)] bg-[var(--bg)] shadow-sm">
                <div className="border-b border-[var(--line)] bg-[var(--bg-subtle)] px-3 py-2 text-center text-[11px] text-[var(--ink-muted)]">
                    <span className="inline-block max-w-full truncate">
                        {subdomain || 'nama-event'}.{portalBase}
                    </span>
                </div>
                <div
                    className="min-h-[420px] p-4"
                    style={{ backgroundColor: surface, fontFamily, color: '#15171A' }}
                >
                    <div className="flex items-center justify-between gap-2 border-b border-[#E6E8EB] pb-3">
                        <div className="flex min-w-0 items-center gap-2">
                            {branding.logo_token ? (
                                <img
                                    src={`/media/${branding.logo_token}`}
                                    alt="Logo event"
                                    className="h-7 w-7 shrink-0 rounded-md border border-[#E6E8EB] object-cover"
                                />
                            ) : (
                                <div
                                    className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-[12px] font-semibold"
                                    style={{ backgroundColor: accent, color: onAccent }}
                                >
                                    {(branding.nama_penyelenggara || judul || 'R').slice(0, 1).toUpperCase()}
                                </div>
                            )}
                            <span className="truncate text-[13px] font-semibold">
                                {branding.nama_penyelenggara || 'Penyelenggara'}
                            </span>
                        </div>
                    </div>

                    {branding.poster_token ? (
                        <img
                            src={`/media/${branding.poster_token}`}
                            alt="Poster event"
                            className="mt-3 aspect-[16/10] w-full rounded-[10px] border border-[#E6E8EB] object-cover"
                        />
                    ) : null}

                    <div className="mt-4">
                        <h3 className="text-[20px] font-semibold leading-tight">
                            {judul || 'Judul event Anda'}
                        </h3>
                        <p className="mt-1.5 text-[12px] leading-relaxed text-[#5B6068]">
                            {deskripsi || 'Ringkasan singkat event akan tampil di sini.'}
                        </p>
                        {jadwal || lokasi ? (
                            <p className="mt-1.5 text-[11px] text-[#5B6068]">
                                {[jadwal, lokasi].filter(Boolean).join(' | ')}
                            </p>
                        ) : null}
                        <span
                            className="mt-3 inline-flex min-h-[36px] items-center rounded-[8px] px-3 text-[12px] font-medium"
                            style={{ backgroundColor: accent, color: onAccent }}
                        >
                            {branding.template_slug === 'seminar'
                                ? 'Pilih sesi'
                                : branding.template_slug === 'komunitas'
                                  ? 'Ikut kegiatan'
                                  : 'Lihat kategori'}
                        </span>
                    </div>

                    <div className="mt-5 space-y-2 border-t border-[#E6E8EB] pt-4">
                        <p className="text-[12px] font-semibold">Kategori</p>
                        {activeCats.length === 0 ? (
                            <p className="text-[11px] text-[#5B6068]">
                                Belum ada kategori aktif.
                            </p>
                        ) : (
                            activeCats.slice(0, 3).map((cat) => (
                                <div
                                    key={cat.id}
                                    className="flex items-center justify-between gap-2 rounded-[8px] border border-[#E6E8EB] bg-white px-2.5 py-2 text-[12px]"
                                >
                                    <span className="truncate font-medium">{cat.nama}</span>
                                    <span className="shrink-0 font-semibold" style={{ color: accent }}>
                                        {formatRupiah(cat.harga)}
                                    </span>
                                </div>
                            ))
                        )}
                    </div>

                    <div className="mt-6 flex items-center justify-between border-t border-[#E6E8EB] pt-3 text-[10px] text-[#5B6068]">
                        <span className="truncate">
                            {branding.nama_penyelenggara || 'Penyelenggara'}
                        </span>
                        <span>Ranavault</span>
                    </div>
                </div>
            </div>
        </aside>
    );
}
