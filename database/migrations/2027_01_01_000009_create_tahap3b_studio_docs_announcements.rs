use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("event_documents", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.big_integer("media_file_id");
            table.string("group_key").length(80);
            table.string("judul").length(140);
            table.integer("versi").default(1);
            table.string("akses").length(20).default("umum");
            table.timestamp("diarsipkan_pada").nullable();
            table.timestamps();

            table.unique(["event_id", "group_key", "versi"]);
            table.index(["event_id", "akses"]);
        })
        .await?;

    // Use NO ACTION (not RESTRICT) so deleting an organization cascades cleanly across the diamond FK graph.
    tx.query(
        "ALTER TABLE event_documents ADD CONSTRAINT event_documents_media_file_id_fk FOREIGN KEY (media_file_id) REFERENCES media_files(id) ON DELETE NO ACTION",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE event_documents ADD CONSTRAINT event_documents_akses_check CHECK (akses IN ('umum','peserta'))",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE event_documents ADD CONSTRAINT event_documents_versi_check CHECK (versi >= 1)",
    )
    .statement()
    .await?;

    tx.schema()
        .create("announcements", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("judul").length(140);
            table.text("isi");
            table.string("akses").length(20).default("umum");
            table.boolean("disematkan").default(false);
            table.boolean("kirim_email").default(false);
            table.timestamp("diterbitkan_pada").nullable();
            table.timestamp("email_dikirim_pada").nullable();
            table.timestamp("diarsipkan_pada").nullable();
            table.timestamps();
        })
        .await?;

    tx.query(
        "ALTER TABLE announcements ADD CONSTRAINT announcements_akses_check CHECK (akses IN ('umum','peserta'))",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE INDEX announcements_event_published_idx ON announcements (event_id, diterbitkan_pada DESC)",
    )
    .statement()
    .await?;

    tx.schema()
        .create("event_branding_revisions", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.integer("versi");
            table.jsonb("snapshot_json").default("{}");
            table
                .foreign_id("created_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("created_at");

            table.unique(["event_id", "versi"]);
        })
        .await?;

    tx.query(
        "ALTER TABLE event_branding_revisions ADD CONSTRAINT event_branding_revisions_versi_check CHECK (versi >= 1)",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE INDEX event_branding_revisions_event_versi_idx ON event_branding_revisions (event_id, versi DESC)",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("event_brandings", |table| {
            table.string("gaya_linimasa").length(20).default("kartu");
            table.jsonb("section_styles_json").default("{}");
            table.jsonb("decorations_json").default("{}");
            table
                .jsonb("section_order_json")
                .default(r#"["kategori","linimasa","dokumen","pengumuman","faq","kontak"]"#);
            table.jsonb("draft_json").nullable();
            table.integer("active_revision").default(0);
        })
        .await?;

    tx.query(
        "ALTER TABLE event_brandings ADD CONSTRAINT event_brandings_gaya_linimasa_check CHECK (gaya_linimasa IN ('kartu','garis','jalur'))",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("categories", |table| {
            table
                .foreign_id("image_media_id")
                .nullable()
                .references("media_files")
                .null_on_delete();
            table.index(["image_media_id"]);
        })
        .await?;

    // Mandatory order: drop old CHECK -> map legacy rows -> install new 8-type CHECK.
    tx.query("ALTER TABLE form_fields DROP CONSTRAINT form_fields_jenis_check")
        .statement()
        .await?;
    tx.query("UPDATE form_fields SET jenis = 'teks_panjang' WHERE jenis = 'paragraf'")
        .statement()
        .await?;
    tx.query("UPDATE form_fields SET jenis = 'teks_pendek' WHERE jenis IN ('email', 'tautan')")
        .statement()
        .await?;
    tx.query("UPDATE form_fields SET jenis = 'whatsapp' WHERE jenis = 'nomor_hp'")
        .statement()
        .await?;
    tx.query("UPDATE form_fields SET jenis = 'pilihan_ganda' WHERE jenis = 'kotak_centang'")
        .statement()
        .await?;
    tx.query(
        "ALTER TABLE form_fields ADD CONSTRAINT form_fields_jenis_check CHECK (jenis IN ('teks_pendek','teks_panjang','angka','pilihan_tunggal','pilihan_ganda','tanggal','whatsapp','unggah_berkas'))",
    )
    .statement()
    .await?;

    Ok(())
}
