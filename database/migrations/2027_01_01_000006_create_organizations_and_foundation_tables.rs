use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("organizations", |table| {
            table.id();
            table.string("nama");
            table.string("slug").unique();
            table.text("info_pembayaran").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("organization_members", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("peran");
            table.timestamps();

            table.unique(["organization_id", "user_id"]);
            table.index(["user_id"]);
        })
        .await?;

    tx.query(
        "ALTER TABLE organization_members ADD CONSTRAINT organization_members_peran_check CHECK (peran IN ('pemilik','admin_event','verifikator','petugas_check_in'))",
    )
    .statement()
    .await?;

    tx.schema()
        .create("organization_invitations", |table| {
            table.id();
            table.foreign_id("organization_id").constrained().cascade_on_delete();
            table.string("email");
            table.string("peran");
            table.string("token_hash").unique();
            table
                .foreign_id("invited_by_user_id")
                .references("users")
                .cascade_on_delete();
            table.timestamp("expires_at");
            table.timestamp("accepted_at").nullable();
            table.timestamp("cancelled_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.query(
        "ALTER TABLE organization_invitations ADD CONSTRAINT organization_invitations_peran_check CHECK (peran IN ('pemilik','admin_event','verifikator','petugas_check_in'))",
    )
    .statement()
    .await?;

    tx.query(
        "CREATE UNIQUE INDEX organization_invitations_open_unique ON organization_invitations (organization_id, LOWER(email)) WHERE accepted_at IS NULL AND cancelled_at IS NULL",
    )
    .statement()
    .await?;

    tx.schema()
        .create("brand_kits", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .unique()
                .constrained()
                .cascade_on_delete();
            table.string("nama_penyelenggara").nullable();
            table.string("warna_utama").default("#2F5BD8");
            table.string("font_pasangan").default("inter");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("activity_logs", |table| {
            table.id();
            table
                .foreign_id("organization_id")
                .nullable()
                .constrained()
                .cascade_on_delete();
            table
                .foreign_id("actor_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("aksi");
            table.string("objek_tipe");
            table.big_integer("objek_id").nullable();
            table.text("ringkasan");
            table.jsonb("metadata").default("{}");
            table.timestamp("created_at");

            table.index(["actor_user_id"]);
        })
        .await?;

    tx.query(
        "CREATE INDEX activity_logs_org_created_idx ON activity_logs (organization_id, created_at DESC)",
    )
    .statement()
    .await?;

    Ok(())
}
