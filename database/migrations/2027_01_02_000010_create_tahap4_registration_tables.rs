use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("participants", |table| {
            table.id();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("email").length(255);
            table.string("nama").length(120);
            table.string("whatsapp").length(32).nullable();
            table.string("asal_instansi").length(160).nullable();
            table.string("password_hash").length(255).nullable();
            table.timestamp("email_terverifikasi_pada").nullable();
            table.timestamps();

            table.unique(["event_id", "email"]);
        })
        .await?;

    tx.schema()
        .alter("registrations", |table| {
            table
                .foreign_id("participant_id")
                .nullable()
                .references("participants")
                .null_on_delete();
            table.string("nomor_pendaftaran").length(32).nullable();
            table.string("status_token").length(96).nullable();
            table.string("whatsapp").length(32).nullable();
            table.string("asal_instansi").length(160).nullable();
            table.integer("kode_unik").default(0);
            table.boolean("persetujuan_data").default(false);
            table.boolean("di_bawah_umur").default(false);
            table.boolean("persetujuan_wali").default(false);
            table.string("nama_wali").length(120).nullable();
            table.text("catatan_panitia").nullable();
        })
        .await?;

    tx.query(
        "CREATE UNIQUE INDEX registrations_event_nomor_uidx ON registrations (event_id, nomor_pendaftaran) WHERE nomor_pendaftaran IS NOT NULL",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE UNIQUE INDEX registrations_status_token_uidx ON registrations (status_token) WHERE status_token IS NOT NULL",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE registrations ADD CONSTRAINT registrations_kode_unik_check CHECK (kode_unik >= 0 AND kode_unik <= 999)",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE registrations ADD CONSTRAINT registrations_status_check CHECK (status IN ('menunggu_bayar','menunggu_verifikasi','lunas','ditolak','kedaluwarsa','dibatalkan'))",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE INDEX registrations_event_status_created_idx ON registrations (event_id, status, created_at DESC)",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE INDEX registrations_event_category_idx ON registrations (event_id, category_id)",
    )
    .statement()
    .await?;

    tx.schema()
        .create("teams", |table| {
            table.id();
            table
                .foreign_id("registration_id")
                .unique()
                .constrained()
                .cascade_on_delete();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.string("nama_tim").length(120);
            table.string("asal_instansi").length(160);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("team_members", |table| {
            table.id();
            table.foreign_id("team_id").constrained().cascade_on_delete();
            table.string("nama").length(120);
            table.string("email").length(255);
            table.string("whatsapp").length(32);
            table.string("peran").length(16);
            table.integer("urutan").default(0);
            table.timestamps();

            table.unique(["team_id", "email"]);
        })
        .await?;
    tx.query(
        "ALTER TABLE team_members ADD CONSTRAINT team_members_peran_check CHECK (peran IN ('ketua','anggota'))",
    )
    .statement()
    .await?;

    tx.schema()
        .create("registration_answers", |table| {
            table.id();
            table
                .foreign_id("registration_id")
                .constrained()
                .cascade_on_delete();
            table.big_integer("form_field_id");
            table.text("nilai_teks").nullable();
            table.jsonb("nilai_json").nullable();
            table.string("berkas_path").length(512).nullable();
            table.string("berkas_nama_asli").length(255).nullable();
            table.string("berkas_mime").length(100).nullable();
            table.big_integer("berkas_ukuran").nullable();
            table.timestamps();

            table.unique(["registration_id", "form_field_id"]);
        })
        .await?;
    // Use NO ACTION (not RESTRICT) so DELETE FROM organizations cascades cleanly across the diamond FK graph.
    tx.query(
        "ALTER TABLE registration_answers ADD CONSTRAINT registration_answers_form_field_id_fk FOREIGN KEY (form_field_id) REFERENCES form_fields(id) ON DELETE NO ACTION",
    )
    .statement()
    .await?;

    tx.schema()
        .create("submissions", |table| {
            table.id();
            table
                .foreign_id("registration_id")
                .constrained()
                .cascade_on_delete();
            table.foreign_id("event_id").constrained().cascade_on_delete();
            table.foreign_id("category_id").constrained().cascade_on_delete();
            table.string("judul").length(200);
            table.text("deskripsi").nullable();
            table.text("tautan_eksternal").nullable();
            table.string("berkas_path").length(512).nullable();
            table.string("berkas_nama_asli").length(255).nullable();
            table.string("berkas_mime").length(100).nullable();
            table.big_integer("berkas_ukuran").nullable();
            table.timestamp("dikumpulkan_pada").nullable();
            table.timestamp("dikunci_pada").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("payments", |table| {
            table.string("metode").length(32).default("transfer_bank");
            table.integer("jumlah").default(0);
            table
                .foreign_id("diperiksa_oleh")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("diperiksa_pada").nullable();
            table.text("alasan_tolak").nullable();
        })
        .await?;
    tx.query(
        "ALTER TABLE payments ADD CONSTRAINT payments_metode_check CHECK (metode IN ('transfer_bank','qris','gratis'))",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE payments ADD CONSTRAINT payments_jumlah_check CHECK (jumlah >= 0)",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE payments ADD CONSTRAINT payments_status_check CHECK (status IN ('menunggu_verifikasi','disetujui','ditolak'))",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE INDEX payments_registration_created_idx ON payments (registration_id, created_at DESC)",
    )
    .statement()
    .await?;

    Ok(())
}
