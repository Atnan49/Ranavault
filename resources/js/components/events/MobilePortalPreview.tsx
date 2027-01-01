import type { CategoryRecord, EventBrandingRecord } from '../../layouts/EventLayout';

export interface GradientPresetOption {
    slug: string;
    nama: string;
    css: string;
    text_color: string;
    muted_color: string;
    is_dark: boolean;
}

export interface SectionStyleEntry {
    tampil?: boolean;
    mode?: 'default' | 'solid' | 'gradient' | 'image';
    warna_latar?: string;
    preset?: string;
    media_token?: string;
    scrim?: number;
}

export interface StudioDraftState {
    gaya_linimasa?: 'kartu' | 'garis' | 'jalur' | string;
    section_order_json?: string[];
    section_styles_json?: Record<string, SectionStyleEntry>;
    decorations_json?: Record<
        string,
        Array<{ media_token: string; posisi: string; gerak: string }>
    >;
    istilah_json?: Record<string, string>;
}

interface MobilePortalPreviewProps {
    judul: string;
    subdomain: string;
    portalBase: string;
    deskripsi?: string | null;
    jadwal?: string | null;
    lokasi?: string | null;
    branding: EventBrandingRecord;
    categories: CategoryRecord[];
    studio?: StudioDraftState;
    presets?: GradientPresetOption[];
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
    studio,
    presets = [],
}: MobilePortalPreviewProps) {
    const accent = /^#[0-9a-fA-F]{6}$/.test(branding.warna_utama)
        ? branding.warna_utama
        : '#2F5BD8';
    const onAccent = contrastText(accent);
    const surface = SURFACE_BY_TEMPLATE[branding.template_slug] ?? '#F6F7F8';
    const fontFamily = FONT_STACK[branding.font_pasangan] ?? FONT_STACK.inter;
    const activeCats = categories.filter((c) => !c.diarsipkan_pada);
    const istilah = studio?.istilah_json ?? {};
    const styles = studio?.section_styles_json ?? {};
    const timelineStyle = studio?.gaya_linimasa ?? 'kartu';
    const order =
        studio?.section_order_json && studio.section_order_json.length > 0
            ? studio.section_order_json
            : ['kategori', 'linimasa', 'dokumen', 'pengumuman', 'faq', 'kontak'];

    const defaultCta =
        branding.template_slug === 'seminar'
            ? 'Pilih sesi'
            : branding.template_slug === 'komunitas'
              ? 'Ikut kegiatan'
              : 'Lihat kategori';

    const sectionBgStyle = (sec: string): { background?: string; color?: string } => {
        const entry = styles[sec];
        if (!entry || entry.mode === 'default') return {};
        if (entry.mode === 'solid' && entry.warna_latar && /^#[0-9a-fA-F]{6}$/.test(entry.warna_latar)) {
            return { background: entry.warna_latar, color: contrastText(entry.warna_latar) };
        }
        if (entry.mode === 'gradient' && entry.preset) {
            const preset = presets.find((p) => p.slug === entry.preset);
            if (preset) return { background: preset.css, color: preset.text_color };
        }
        if (entry.mode === 'image' && entry.media_token) {
            const alpha = Math.max(0.2, Math.min(0.85, (entry.scrim ?? 55) / 100));
            return {
                background: `linear-gradient(rgba(12,15,20,${alpha}), rgba(12,15,20,${alpha})), url('/media/${entry.media_token}') center/cover`,
                color: '#FFFFFF',
            };
        }
        return {};
    };

    const renderSection = (sec: string) => {
        const entry = styles[sec];
        if (entry?.tampil === false) return null;
        const boxStyle = sectionBgStyle(sec);
        const hasCustomBg = Boolean(boxStyle.background);

        if (sec === 'kategori') {
            return (
                <div
                    key={sec}
                    className={`mt-3 rounded-[10px] ${hasCustomBg ? 'p-3' : 'border-t border-[#E6E8EB] pt-3'}`}
                    style={boxStyle}
                >
                    <p className="text-[12px] font-semibold">
                        {istilah.kategori_label || 'Kategori'}
                    </p>
                    <div className="mt-2 space-y-1.5">
                        {activeCats.length === 0 ? (
                            <p className="text-[11px] opacity-80">Belum ada kategori aktif.</p>
                        ) : (
                            activeCats.slice(0, 3).map((cat) => (
                                <div
                                    key={cat.id}
                                    className="flex items-center justify-between gap-2 rounded-[8px] border border-[#E6E8EB] bg-white px-2 py-1.5 text-[11px] text-[#15171A]"
                                >
                                    <div className="flex min-w-0 items-center gap-2">
                                        {cat.image_token ? (
                                            <img
                                                src={`/media/${cat.image_token}`}
                                                alt=""
                                                className="h-6 w-6 shrink-0 rounded object-cover"
                                            />
                                        ) : null}
                                        <span className="truncate font-medium">{cat.nama}</span>
                                    </div>
                                    <span className="shrink-0 font-semibold" style={{ color: accent }}>
                                        {formatRupiah(cat.harga)}
                                    </span>
                                </div>
                            ))
                        )}
                    </div>
                </div>
            );
        }

        if (sec === 'linimasa') {
            return (
                <div
                    key={sec}
                    className={`mt-3 rounded-[10px] ${hasCustomBg ? 'p-3' : 'border-t border-[#E6E8EB] pt-3'}`}
                    style={boxStyle}
                >
                    <p className="text-[12px] font-semibold">
                        {istilah.linimasa_label || 'Linimasa'}
                    </p>
                    {timelineStyle === 'garis' ? (
                        <div
                            className="mt-2 space-y-1.5 border-l-2 pl-2.5 text-[11px]"
                            style={{ borderColor: accent }}
                        >
                            <div>10 Mei · Pendaftaran</div>
                            <div>20 Mei · Penjurian</div>
                        </div>
                    ) : timelineStyle === 'jalur' ? (
                        <div className="mt-2 grid grid-cols-2 gap-1.5 text-[10px] text-[#15171A]">
                            <div
                                className="rounded border border-[#E6E8EB] bg-white p-1.5"
                                style={{ borderTop: `2px solid ${accent}` }}
                            >
                                10 Mei
                            </div>
                            <div
                                className="rounded border border-[#E6E8EB] bg-white p-1.5"
                                style={{ borderTop: `2px solid ${accent}` }}
                            >
                                20 Mei
                            </div>
                        </div>
                    ) : (
                        <div className="mt-2 space-y-1 text-[11px] text-[#15171A]">
                            <div className="rounded border border-[#E6E8EB] bg-white px-2 py-1">
                                10 Mei · Pendaftaran
                            </div>
                        </div>
                    )}
                </div>
            );
        }

        const labelMap: Record<string, string> = {
            dokumen: istilah.dokumen_label || 'Dokumen & panduan',
            pengumuman: istilah.pengumuman_label || 'Pengumuman',
            faq: istilah.faq_label || 'Tanya jawab',
            kontak: istilah.kontak_label || 'Kontak panitia',
        };
        if (!labelMap[sec]) return null;
        return (
            <div
                key={sec}
                className={`mt-3 rounded-[10px] ${hasCustomBg ? 'p-3' : 'border-t border-[#E6E8EB] pt-3'}`}
                style={boxStyle}
            >
                <p className="text-[12px] font-semibold">{labelMap[sec]}</p>
                <p className="mt-1 text-[10px] opacity-75">
                    Ringkasan bagian {labelMap[sec].toLowerCase()}.
                </p>
            </div>
        );
    };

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
                            {istilah.cta_label || defaultCta}
                        </span>
                    </div>

                    {order.map((sec) => renderSection(sec))}

                    <div className="mt-5 flex items-center justify-between border-t border-[#E6E8EB] pt-3 text-[10px] text-[#5B6068]">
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
