use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("templates", |table| {
            table.id();
            table.string("slug").unique();
            table.string("nama");
            table.string("jenis");
            table.jsonb("config_json").default("{}");
            table.integer("versi").default(1);
            table.integer("harga").default(0);
            table.string("status").default("aktif");
            table.timestamps();
        })
        .await?;

    tx.query(
        "ALTER TABLE templates ADD CONSTRAINT templates_jenis_check CHECK (jenis IN ('lomba','seminar','komunitas'))",
    )
    .statement()
    .await?;

    tx.schema()
        .create("media_files", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("public_token").length(64).unique();
            table.string("path").unique();
            table.string("original_name");
            table.string("mime_type");
            table.big_integer("size_bytes");
            table.boolean("is_public").default(true);
            table.timestamp("created_at");

            table.index(["organization_id"]);
        })
        .await?;

    tx.schema()
        .alter("events", |table| {
            table.string("jenis").default("lomba");
            table.text("deskripsi_singkat").nullable();
            table.string("jadwal_teks").nullable();
            table.string("lokasi").nullable();
            table.date("tanggal_mulai").nullable();
            table.date("tanggal_selesai").nullable();
            table.date("original_end_date").nullable();
            table.integer("grace_days").default(30);
            table.string("mode_akses_peserta").default("tanpa_akun");
            table.boolean("subdomain_terpilih").default(true);
            table.string("bank_nama").nullable();
            table.string("rekening_nomor").nullable();
            table.string("rekening_atas_nama").nullable();
            table.text("info_pembayaran").nullable();
            table
                .foreign_id("qris_media_id")
                .nullable()
                .references("media_files")
                .null_on_delete();
            table.integer("batas_bayar_jam").default(24);
            table.timestamp("published_at").nullable();

            table.index(["organization_id", "status"]);
        })
        .await?;

    tx.query(
        "ALTER TABLE events ADD CONSTRAINT events_jenis_check CHECK (jenis IN ('lomba','seminar','komunitas'))",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE events ADD CONSTRAINT events_status_check CHECK (status IN ('draf','terbit','selesai','diblokir'))",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE events ADD CONSTRAINT events_mode_akses_check CHECK (mode_akses_peserta IN ('tanpa_akun','dengan_akun'))",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE events ADD CONSTRAINT events_batas_bayar_check CHECK (batas_bayar_jam IN (12,24,48))",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("categories", |table| {
            table.string("slug").nullable();
            table.string("jenis").default("perorangan");
            table.integer("anggota_min").default(1);
            table.integer("anggota_maks").default(1);
            table.text("deskripsi").nullable();
            table.timestamp("buka_pada").nullable();
            table.timestamp("tutup_pada").nullable();
            table.timestamp("tenggat_karya").nullable();
            table.jsonb("bobot_penilaian").nullable();
            table.timestamp("diarsipkan_pada").nullable();
        })
        .await?;

    // Backfill unique slug per event for legacy rows before adding UNIQUE(event_id, slug).
    tx.query(
        "UPDATE categories SET slug = LOWER(REGEXP_REPLACE(nama, '[^a-zA-Z0-9]+', '-', 'g')) || '-' || id WHERE slug IS NULL",
    )
    .statement()
    .await?;

    tx.query(
        "ALTER TABLE categories ADD CONSTRAINT categories_event_slug_unique UNIQUE (event_id, slug)",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE categories ADD CONSTRAINT categories_anggota_bounds CHECK (anggota_min >= 1 AND anggota_maks >= anggota_min)",
    )
    .statement()
    .await?;

    tx.schema()
        .create("event_brandings", |table| {
            table.id();
            table
                .foreign_id("event_id")
                .unique()
                .constrained()
                .cascade_on_delete();
            table.string("template_slug");
            table.string("nama_penyelenggara").nullable();
            table.string("warna_utama").default("#2F5BD8");
            table.string("font_pasangan").default("inter");
            table
                .foreign_id("logo_media_id")
                .nullable()
                .references("media_files")
                .null_on_delete();
            table
                .foreign_id("poster_media_id")
                .nullable()
                .references("media_files")
                .null_on_delete();
            table.jsonb("istilah_json").default("{}");
            table.timestamps();
        })
        .await?;

    tx.query(
        "ALTER TABLE event_brandings ADD CONSTRAINT event_brandings_template_slug_fk FOREIGN KEY (template_slug) REFERENCES templates(slug) ON DELETE RESTRICT",
    )
    .statement()
    .await?;

    tx.schema()
        .create("event_sections", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("jenis");
            table.jsonb("isi_json").default("{}");
            table.integer("urutan").default(0);
            table.boolean("tampil").default(true);
            table.timestamps();

            table.unique(["event_id", "jenis"]);
        })
        .await?;

    tx.query(
        "ALTER TABLE event_sections ADD CONSTRAINT event_sections_jenis_check CHECK (jenis IN ('linimasa','faq','kontak'))",
    )
    .statement()
    .await?;

    tx.schema()
        .create("price_waves", |table| {
            table.id();
            table.foreign_id("category_id").constrained().cascade_on_delete();
            table.string("nama");
            table.integer("harga");
            table.timestamp("mulai_pada");
            table.timestamp("berakhir_pada");
            table.timestamps();

            table.index(["category_id"]);
        })
        .await?;

    tx.query(
        "ALTER TABLE price_waves ADD CONSTRAINT price_waves_bounds_check CHECK (harga >= 0 AND berakhir_pada > mulai_pada)",
    )
    .statement()
    .await?;

    tx.schema()
        .create("form_fields", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("label");
            table.string("jenis");
            table.boolean("wajib").default(false);
            table.jsonb("opsi_json").default("[]");
            table.integer("urutan").default(0);
            table.boolean("is_system").default(false);
            table.timestamp("diarsipkan_pada").nullable();
            table.timestamps();

            table.index(["event_id", "urutan"]);
        })
        .await?;

    tx.query(
        "ALTER TABLE form_fields ADD CONSTRAINT form_fields_jenis_check CHECK (jenis IN ('teks_pendek','paragraf','email','nomor_hp','pilihan_tunggal','kotak_centang','tanggal','tautan'))",
    )
    .statement()
    .await?;

    tx.schema()
        .create("event_reports", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("kategori_alasan");
            table.text("alasan");
            table.string("pelapor_email").nullable();
            table.string("ip_hash").nullable();
            table.string("status").default("baru");
            table.timestamp("created_at");

            table.index(["event_id", "status"]);
        })
        .await?;

    tx.query(
        r##"INSERT INTO templates (slug, nama, jenis, config_json, versi, harga, status, created_at, updated_at)
VALUES
  ('lomba', 'Lomba', 'lomba', '{"label":"Kompetisi","hero_layout":"split_poster","surface":"#F6F7F8","accent_default":"#2F5BD8","section_order":["kategori","linimasa","faq","kontak"],"cta_label":"Lihat kategori"}'::jsonb, 1, 0, 'aktif', NOW(), NOW()),
  ('seminar', 'Seminar', 'seminar', '{"label":"Seminar & Talkshow","hero_layout":"editorial_band","surface":"#FFFFFF","accent_default":"#1F4B99","section_order":["linimasa","kategori","faq","kontak"],"cta_label":"Pilih sesi"}'::jsonb, 1, 0, 'aktif', NOW(), NOW()),
  ('komunitas', 'Komunitas', 'komunitas', '{"label":"Kegiatan Komunitas","hero_layout":"open_poster","surface":"#F8F6F1","accent_default":"#1D6F5E","section_order":["kategori","linimasa","kontak","faq"],"cta_label":"Ikut kegiatan"}'::jsonb, 1, 0, 'aktif', NOW(), NOW())
ON CONFLICT (slug) DO NOTHING"##,
    )
    .statement()
    .await?;

    Ok(())
}
