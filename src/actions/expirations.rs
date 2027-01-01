use std::collections::BTreeMap;

use laravel::db;
use laravel::time::Timestamp;

pub async fn release_expired_registrations(now: Timestamp) -> laravel::Result<u64> {
    db::transaction(async |tx| {
        let rows = db::query!(
            tx,
            "UPDATE registrations SET status = 'kedaluwarsa', kuota_dilepas_pada = {now}, updated_at = {now} WHERE status = 'menunggu_bayar' AND bukti_diunggah_pada IS NULL AND kuota_dilepas_pada IS NULL AND kedaluwarsa_pada <= {now} RETURNING category_id"
        )
        .select()
        .await?;

        if rows.is_empty() {
            return Ok(0);
        }

        // BTreeMap locks categories in deterministic ascending ID order to avoid deadlocks...
        let mut counts: BTreeMap<i64, i64> = BTreeMap::new();
        for row in &rows {
            let category_id: i64 = row.try_get("category_id")?;
            *counts.entry(category_id).or_insert(0) += 1;
        }

        for (category_id, released) in counts {
            db::query!(
                tx,
                "UPDATE categories SET terisi = GREATEST(terisi - {released}, 0), updated_at = {now} WHERE id = {category_id}"
            )
            .update()
            .await?;
        }

        Ok(rows.len() as u64)
    })
    .await
}
