use laravel::db;
use serde_json::{Map, Value, json};

use crate::actions::activity::record_activity_tx;
use crate::actions::events::{EventActionError, ensure_editable, load_org_event, parse_hex_color};
use crate::models::{EventBranding, EventBrandingRevision};

pub const VALID_SECTIONS: [&str; 6] = [
    "kategori",
    "linimasa",
    "dokumen",
    "pengumuman",
    "faq",
    "kontak",
];

pub const VALID_TIMELINE_STYLES: [&str; 3] = ["kartu", "garis", "jalur"];

pub const VALID_DECO_POSITIONS: [&str; 4] = [
    "kiri_atas",
    "kanan_atas",
    "kiri_bawah",
    "kanan_bawah",
];

pub const VALID_DECO_MOTIONS: [&str; 2] = ["diam", "lembut"];

pub const ALLOWED_ISTILAH_KEYS: [&str; 10] = [
    "kategori_label",
    "daftar_label",
    "cta_label",
    "linimasa_label",
    "dokumen_label",
    "pengumuman_label",
    "faq_label",
    "kontak_label",
    "sebutan_peserta",
    "pesan_sukses",
];

#[derive(Debug, Clone, Copy)]
pub struct GradientPreset {
    pub slug: &'static str,
    pub nama: &'static str,
    pub css: &'static str,
    pub text_color: &'static str,
    pub muted_color: &'static str,
    pub is_dark: bool,
}

pub const GRADIENT_PRESETS: [GradientPreset; 5] = [
    GradientPreset {
        slug: "senja",
        nama: "Senja",
        css: "linear-gradient(135deg, #4A1D2B 0%, #8C3B2B 100%)",
        text_color: "#FFFFFF",
        muted_color: "#FDE8E1",
        is_dark: true,
    },
    GradientPreset {
        slug: "samudra",
        nama: "Samudra",
        css: "linear-gradient(135deg, #0E2A47 0%, #1D5B79 100%)",
        text_color: "#FFFFFF",
        muted_color: "#DCEEFF",
        is_dark: true,
    },
    GradientPreset {
        slug: "rimba",
        nama: "Rimba",
        css: "linear-gradient(135deg, #133126 0%, #245B43 100%)",
        text_color: "#FFFFFF",
        muted_color: "#DCEFE5",
        is_dark: true,
    },
    GradientPreset {
        slug: "pastel",
        nama: "Pastel",
        css: "linear-gradient(135deg, #F3F6FD 0%, #E7F0EE 100%)",
        text_color: "#15171A",
        muted_color: "#47505A",
        is_dark: false,
    },
    GradientPreset {
        slug: "arang",
        nama: "Arang",
        css: "linear-gradient(135deg, #16181D 0%, #282C35 100%)",
        text_color: "#FFFFFF",
        muted_color: "#D6DAE1",
        is_dark: true,
    },
];

pub fn find_gradient_preset(slug: &str) -> Option<&'static GradientPreset> {
    GRADIENT_PRESETS.iter().find(|p| p.slug == slug)
}

pub fn presets_json() -> Value {
    Value::Array(
        GRADIENT_PRESETS
            .iter()
            .map(|p| {
                json!({
                    "slug": p.slug,
                    "nama": p.nama,
                    "css": p.css,
                    "text_color": p.text_color,
                    "muted_color": p.muted_color,
                    "is_dark": p.is_dark,
                })
            })
            .collect(),
    )
}

#[derive(Debug)]
pub enum BrandingError {
    NotFound,
    Validation(&'static str, String),
    Database(String),
}

impl From<EventActionError> for BrandingError {
    fn from(err: EventActionError) -> Self {
        match err {
            EventActionError::NotFound => Self::NotFound,
            EventActionError::Validation(f, m) => Self::Validation(f, m),
            EventActionError::Forbidden(m) | EventActionError::ButuhPaket(m) => Self::Validation("status", m.to_owned()),
            EventActionError::Conflict(m) => Self::Validation("status", m),
            EventActionError::Database(m) => Self::Database(m),
        }
    }
}

pub fn normalize_section_order(raw: Option<&Value>) -> Vec<&'static str> {
    let mut result = Vec::with_capacity(VALID_SECTIONS.len());
    if let Some(arr) = raw.and_then(Value::as_array) {
        for item in arr {
            if let Some(name) = item.as_str()
                && let Some(&canonical) = VALID_SECTIONS.iter().find(|&&s| s == name.trim())
                && !result.contains(&canonical)
            {
                result.push(canonical);
            }
        }
    }
    for &sec in &VALID_SECTIONS {
        if !result.contains(&sec) {
            result.push(sec);
        }
    }
    result
}

pub fn is_valid_studio_upload_slot(slot: &str) -> bool {
    if let Some(sec) = slot.strip_prefix("bg_") {
        return VALID_SECTIONS.contains(&sec);
    }
    if let Some(rest) = slot.strip_prefix("deco_") {
        if let Some((sec, idx)) = rest.rsplit_once('_') {
            return VALID_SECTIONS.contains(&sec) && matches!(idx, "1" | "2");
        }
    }
    false
}

async fn check_studio_media_tokens_tx(
    tx: &mut db::Transaction<'_>,
    org_id: u64,
    tokens: &[(&'static str, String)],
) -> Result<(), BrandingError> {
    let oid = org_id as i64;
    for (field, raw_tok) in tokens {
        let tok = raw_tok.trim();
        if tok.len() < 16 || tok.len() > 80 {
            return Err(BrandingError::Validation(
                field,
                "Token gambar tidak valid.".to_owned(),
            ));
        }
        let row = db::query!(
            tx,
            "SELECT mf.id FROM media_files mf
             WHERE mf.public_token = {tok}
               AND mf.organization_id = {oid}
               AND mf.is_public = TRUE
               AND mf.mime_type IN ('image/png', 'image/jpeg', 'image/webp')
               AND NOT EXISTS (SELECT 1 FROM events eq WHERE eq.qris_media_id = mf.id)
               AND NOT EXISTS (SELECT 1 FROM event_documents ed WHERE ed.media_file_id = mf.id)
             LIMIT 1"
        )
        .select_one()
        .await
        .map_err(|e| BrandingError::Database(e.to_string()))?;

        if row.is_none() {
            return Err(BrandingError::Validation(
                field,
                "Gambar tidak ditemukan atau tidak boleh dipakai di studio.".to_owned(),
            ));
        }
    }
    Ok(())
}

fn sanitize_istilah(raw: Option<&Value>) -> Value {
    let mut out = Map::new();
    if let Some(obj) = raw.and_then(Value::as_object) {
        for &key in &ALLOWED_ISTILAH_KEYS {
            if let Some(val) = obj.get(key).and_then(Value::as_str) {
                let max_len = if key == "pesan_sukses" { 200 } else { 40 };
                let cleaned: String = val.trim().chars().take(max_len).collect();
                if !cleaned.is_empty() {
                    out.insert(key.to_owned(), Value::String(cleaned));
                }
            }
        }
    }
    Value::Object(out)
}

fn parse_studio_snapshot_syntax(
    raw: &Value,
) -> Result<(Value, Vec<(&'static str, String)>), BrandingError> {
    let mut tokens_to_check = Vec::new();
    let gaya = raw
        .get("gaya_linimasa")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("kartu");
    if !VALID_TIMELINE_STYLES.contains(&gaya) {
        return Err(BrandingError::Validation(
            "gaya_linimasa",
            "Gaya linimasa harus kartu, garis, atau jalur.".to_owned(),
        ));
    }

    let order = normalize_section_order(raw.get("section_order_json"));

    let mut styles_out = Map::new();
    if let Some(styles_obj) = raw.get("section_styles_json").and_then(Value::as_object) {
        for &sec in &VALID_SECTIONS {
            let Some(entry) = styles_obj.get(sec).and_then(Value::as_object) else {
                continue;
            };
            let tampil = entry.get("tampil").and_then(Value::as_bool).unwrap_or(true);
            let mode = entry
                .get("mode")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("default");
            let mut clean_entry = Map::new();
            clean_entry.insert("tampil".to_owned(), Value::Bool(tampil));
            match mode {
                "default" => {
                    clean_entry.insert("mode".to_owned(), json!("default"));
                }
                "solid" => {
                    let warna = entry
                        .get("warna_latar")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .unwrap_or("#FFFFFF");
                    if parse_hex_color(warna).is_none() {
                        return Err(BrandingError::Validation(
                            "section_styles_json",
                            format!("Warna latar bagian {sec} tidak valid."),
                        ));
                    }
                    clean_entry.insert("mode".to_owned(), json!("solid"));
                    clean_entry.insert("warna_latar".to_owned(), json!(warna));
                }
                "gradient" => {
                    let preset = entry
                        .get("preset")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .unwrap_or("");
                    if find_gradient_preset(preset).is_none() {
                        return Err(BrandingError::Validation(
                            "section_styles_json",
                            format!("Preset gradien bagian {sec} tidak dikenal."),
                        ));
                    }
                    clean_entry.insert("mode".to_owned(), json!("gradient"));
                    clean_entry.insert("preset".to_owned(), json!(preset));
                }
                "image" => {
                    let tok = entry
                        .get("media_token")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_owned();
                    tokens_to_check.push(("section_styles_json", tok.clone()));
                    let scrim = entry
                        .get("scrim")
                        .and_then(Value::as_i64)
                        .unwrap_or(65)
                        .clamp(60, 85);
                    clean_entry.insert("mode".to_owned(), json!("image"));
                    clean_entry.insert("media_token".to_owned(), json!(tok));
                    clean_entry.insert("scrim".to_owned(), json!(scrim));
                }
                _ => {
                    return Err(BrandingError::Validation(
                        "section_styles_json",
                        format!("Mode latar bagian {sec} tidak valid."),
                    ));
                }
            }
            styles_out.insert(sec.to_owned(), Value::Object(clean_entry));
        }
    }

    let mut decos_out = Map::new();
    if let Some(decos_obj) = raw.get("decorations_json").and_then(Value::as_object) {
        for &sec in &VALID_SECTIONS {
            let Some(arr) = decos_obj.get(sec).and_then(Value::as_array) else {
                continue;
            };
            if arr.len() > 2 {
                return Err(BrandingError::Validation(
                    "decorations_json",
                    format!("Maksimal 2 hiasan untuk bagian {sec}."),
                ));
            }
            let mut clean_items = Vec::with_capacity(arr.len());
            for item in arr {
                let Some(obj) = item.as_object() else {
                    return Err(BrandingError::Validation(
                        "decorations_json",
                        "Format hiasan tidak valid.".to_owned(),
                    ));
                };
                let tok = obj
                    .get("media_token")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_owned();
                tokens_to_check.push(("decorations_json", tok.clone()));
                let posisi = obj
                    .get("posisi")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("kanan_atas");
                if !VALID_DECO_POSITIONS.contains(&posisi) {
                    return Err(BrandingError::Validation(
                        "decorations_json",
                        "Posisi hiasan tidak valid.".to_owned(),
                    ));
                }
                let gerak = obj
                    .get("gerak")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("diam");
                if !VALID_DECO_MOTIONS.contains(&gerak) {
                    return Err(BrandingError::Validation(
                        "decorations_json",
                        "Pilihan gerak hiasan tidak valid.".to_owned(),
                    ));
                }
                clean_items.push(json!({
                    "media_token": tok,
                    "posisi": posisi,
                    "gerak": gerak,
                }));
            }
            if !clean_items.is_empty() {
                decos_out.insert(sec.to_owned(), Value::Array(clean_items));
            }
        }
    }

    let istilah = sanitize_istilah(raw.get("istilah_json"));

    Ok((
        json!({
            "gaya_linimasa": gaya,
            "section_styles_json": Value::Object(styles_out),
            "decorations_json": Value::Object(decos_out),
            "section_order_json": order,
            "istilah_json": istilah,
        }),
        tokens_to_check,
    ))
}

async fn validate_studio_snapshot_tx(
    tx: &mut db::Transaction<'_>,
    org_id: u64,
    raw: &Value,
) -> Result<Value, BrandingError> {
    let (snapshot, tokens) = parse_studio_snapshot_syntax(raw)?;
    check_studio_media_tokens_tx(tx, org_id, &tokens).await?;
    Ok(snapshot)
}

pub async fn validate_studio_snapshot(org_id: u64, raw: &Value) -> Result<Value, BrandingError> {
    let (snapshot, tokens) = parse_studio_snapshot_syntax(raw)?;
    let oid = org_id as i64;
    for (field, raw_tok) in tokens {
        let tok = raw_tok.trim();
        if tok.len() < 16 || tok.len() > 80 {
            return Err(BrandingError::Validation(
                field,
                "Token gambar tidak valid.".to_owned(),
            ));
        }
        let row = db::query!(
            "SELECT mf.id FROM media_files mf
             WHERE mf.public_token = {tok}
               AND mf.organization_id = {oid}
               AND mf.is_public = TRUE
               AND mf.mime_type IN ('image/png', 'image/jpeg', 'image/webp')
               AND NOT EXISTS (SELECT 1 FROM events eq WHERE eq.qris_media_id = mf.id)
               AND NOT EXISTS (SELECT 1 FROM event_documents ed WHERE ed.media_file_id = mf.id)
             LIMIT 1"
        )
        .select_one()
        .await
        .map_err(|e| BrandingError::Database(e.to_string()))?;

        if row.is_none() {
            return Err(BrandingError::Validation(
                field,
                "Gambar tidak ditemukan atau tidak boleh dipakai di studio.".to_owned(),
            ));
        }
    }
    Ok(snapshot)
}

pub fn live_snapshot_from_branding(b: &EventBranding) -> Value {
    json!({
        "gaya_linimasa": b.gaya_linimasa,
        "section_styles_json": b.section_styles_json,
        "decorations_json": b.decorations_json,
        "section_order_json": normalize_section_order(Some(&b.section_order_json)),
        "istilah_json": b.istilah_json,
    })
}

pub async fn save_branding_draft(
    org_id: u64,
    event_id: u64,
    raw: Value,
) -> Result<Value, BrandingError> {
    let event = load_org_event(org_id, event_id).await?;
    ensure_editable(&event)?;

    let eid = event_id as i64;
    let oid = org_id as i64;
    let now = laravel::now();

    let tx_outcome = db::transaction(async |tx| {
        let locked = db::query!(
            tx,
            "SELECT status FROM events WHERE id = {eid} AND organization_id = {oid} FOR UPDATE"
        )
        .select_one()
        .await?;
        let Some(row) = locked else {
            return Ok(Err(BrandingError::NotFound));
        };
        let status: String = row.try_get("status")?;
        if matches!(status.as_str(), "selesai" | "diblokir") {
            return Ok(Err(BrandingError::Validation(
                "status",
                "Event yang sudah selesai atau diblokir bersifat baca saja.".to_owned(),
            )));
        }

        let validated = match validate_studio_snapshot_tx(tx, org_id, &raw).await {
            Ok(v) => v,
            Err(err) => return Ok(Err(err)),
        };
        let draft_str = serde_json::to_string(&validated).unwrap_or_else(|_| "{}".to_owned());

        db::query!(
            tx,
            "INSERT INTO event_brandings (event_id, template_slug, draft_json, istilah_json, created_at, updated_at)
             VALUES ({eid}, (SELECT jenis FROM events WHERE id = {eid}), {draft_str}::jsonb, '{{}}'::jsonb, {now}, {now})
             ON CONFLICT (event_id) DO UPDATE SET draft_json = EXCLUDED.draft_json, updated_at = EXCLUDED.updated_at"
        )
        .statement()
        .await?;

        Ok::<Result<Value, BrandingError>, laravel::Error>(Ok(validated))
    })
    .await
    .map_err(|e| BrandingError::Database(e.to_string()))?;

    tx_outcome
}

pub async fn publish_branding(
    org_id: u64,
    event_id: u64,
    actor_user_id: u64,
) -> Result<EventBrandingRevision, BrandingError> {
    let event = load_org_event(org_id, event_id).await?;
    ensure_editable(&event)?;

    let eid = event_id as i64;
    let oid = org_id as i64;
    let uid = actor_user_id as i64;
    let now = laravel::now();

    // Lock the event row first, then read draft_json inside the transaction to prevent TOCTOU overwrite.
    let tx_outcome = db::transaction(async |tx| {
        let locked = db::query!(
            tx,
            "SELECT status FROM events WHERE id = {eid} AND organization_id = {oid} FOR UPDATE"
        )
        .select_one()
        .await?;
        let Some(row) = locked else {
            return Ok(Err(BrandingError::NotFound));
        };
        let status: String = row.try_get("status")?;
        if matches!(status.as_str(), "selesai" | "diblokir") {
            return Ok(Err(BrandingError::Validation(
                "status",
                "Event yang sudah selesai atau diblokir bersifat baca saja.".to_owned(),
            )));
        }

        let brand_row = db::query!(
            tx,
            "SELECT gaya_linimasa, section_styles_json, decorations_json, section_order_json, istilah_json, draft_json
             FROM event_brandings WHERE event_id = {eid} FOR UPDATE"
        )
        .select_one()
        .await?;

        let source = if let Some(b) = brand_row {
            let draft: Option<Value> = b.try_get("draft_json")?;
            if let Some(d) = draft {
                d
            } else {
                let gaya_cur: String = b.try_get("gaya_linimasa")?;
                let styles_cur: Value = b.try_get("section_styles_json")?;
                let decos_cur: Value = b.try_get("decorations_json")?;
                let order_cur: Value = b.try_get("section_order_json")?;
                let istilah_cur: Value = b.try_get("istilah_json")?;
                json!({
                    "gaya_linimasa": gaya_cur,
                    "section_styles_json": styles_cur,
                    "decorations_json": decos_cur,
                    "section_order_json": normalize_section_order(Some(&order_cur)),
                    "istilah_json": istilah_cur,
                })
            }
        } else {
            json!({})
        };

        let validated = match validate_studio_snapshot_tx(tx, org_id, &source).await {
            Ok(v) => v,
            Err(err) => return Ok(Err(err)),
        };

        let gaya = validated
            .get("gaya_linimasa")
            .and_then(Value::as_str)
            .unwrap_or("kartu")
            .to_owned();
        let styles_val = validated
            .get("section_styles_json")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let decos_val = validated
            .get("decorations_json")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let order_val = validated
            .get("section_order_json")
            .cloned()
            .unwrap_or_else(|| json!(VALID_SECTIONS));
        let istilah_val = validated
            .get("istilah_json")
            .cloned()
            .unwrap_or_else(|| json!({}));

        let styles_str = serde_json::to_string(&styles_val).unwrap_or_else(|_| "{}".to_owned());
        let decos_str = serde_json::to_string(&decos_val).unwrap_or_else(|_| "{}".to_owned());
        let order_str = serde_json::to_string(&order_val).unwrap_or_else(|_| "[]".to_owned());
        let istilah_str = serde_json::to_string(&istilah_val).unwrap_or_else(|_| "{}".to_owned());
        let snap_str = serde_json::to_string(&validated).unwrap_or_else(|_| "{}".to_owned());

        let ver_row = db::query!(
            tx,
            "SELECT COALESCE(MAX(versi), 0) AS max_v FROM event_branding_revisions WHERE event_id = {eid}"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("max version query failed"))?;
        let max_v: i32 = ver_row.try_get("max_v")?;
        let next_v = max_v + 1;

        let ins = db::query!(
            tx,
            "INSERT INTO event_branding_revisions (event_id, versi, snapshot_json, created_by_user_id, created_at)
             VALUES ({eid}, {next_v}, {snap_str}::jsonb, {uid}, {now}) RETURNING id"
        )
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("revision insert failed"))?;
        let rid: i64 = ins.try_get("id")?;

        db::query!(
            tx,
            "INSERT INTO event_brandings (event_id, template_slug, gaya_linimasa, section_styles_json, decorations_json, section_order_json, istilah_json, draft_json, active_revision, created_at, updated_at)
             VALUES ({eid}, (SELECT jenis FROM events WHERE id = {eid}), {gaya}, {styles_str}::jsonb, {decos_str}::jsonb, {order_str}::jsonb, {istilah_str}::jsonb, NULL, {next_v}, {now}, {now})
             ON CONFLICT (event_id) DO UPDATE SET
               gaya_linimasa = EXCLUDED.gaya_linimasa,
               section_styles_json = EXCLUDED.section_styles_json,
               decorations_json = EXCLUDED.decorations_json,
               section_order_json = EXCLUDED.section_order_json,
               istilah_json = EXCLUDED.istilah_json,
               draft_json = NULL,
               active_revision = EXCLUDED.active_revision,
               updated_at = EXCLUDED.updated_at"
        )
        .statement()
        .await?;

        // Sync visibility for sections stored in event_sections.
        if let Some(styles_obj) = styles_val.as_object() {
            for kind in ["linimasa", "faq", "kontak"] {
                if let Some(tampil) = styles_obj
                    .get(kind)
                    .and_then(|v| v.get("tampil"))
                    .and_then(Value::as_bool)
                {
                    db::query!(
                        tx,
                        "UPDATE event_sections SET tampil = {tampil}, updated_at = {now}
                         WHERE event_id = {eid} AND jenis = {kind}"
                    )
                    .update()
                    .await?;
                }
            }
        }

        record_activity_tx(
            tx,
            Some(org_id),
            Some(actor_user_id),
            "branding.published",
            "event",
            Some(event_id),
            &format!("Tampilan portal event diterbitkan (revisi v{next_v})"),
            json!({ "versi": next_v }),
        )
        .await?;

        Ok::<Result<u64, BrandingError>, laravel::Error>(Ok(rid as u64))
    })
    .await
    .map_err(|e| BrandingError::Database(e.to_string()))?;

    let rev_id = tx_outcome?;
    EventBrandingRevision::find(rev_id)
        .await
        .map_err(|e| BrandingError::Database(e.to_string()))?
        .ok_or(BrandingError::NotFound)
}

pub async fn restore_branding_revision(
    org_id: u64,
    event_id: u64,
    revision_id: u64,
) -> Result<Value, BrandingError> {
    let event = load_org_event(org_id, event_id).await?;
    ensure_editable(&event)?;

    let rev = EventBrandingRevision::first_where(
        EventBrandingRevision::id.eq(revision_id)
            & EventBrandingRevision::event_id.eq(event_id),
    )
    .await
    .map_err(|e| BrandingError::Database(e.to_string()))?
    .ok_or(BrandingError::NotFound)?;

    let raw_draft = json!({
        "gaya_linimasa": rev
            .snapshot_json
            .get("gaya_linimasa")
            .and_then(Value::as_str)
            .filter(|s| VALID_TIMELINE_STYLES.contains(s))
            .unwrap_or("kartu"),
        "section_styles_json": rev
            .snapshot_json
            .get("section_styles_json")
            .filter(|v| v.is_object())
            .cloned()
            .unwrap_or_else(|| json!({})),
        "decorations_json": rev
            .snapshot_json
            .get("decorations_json")
            .filter(|v| v.is_object())
            .cloned()
            .unwrap_or_else(|| json!({})),
        "section_order_json": normalize_section_order(rev.snapshot_json.get("section_order_json")),
        "istilah_json": sanitize_istilah(rev.snapshot_json.get("istilah_json")),
    });

    // Re-validate every media_token, preset, and rule before restoring to draft_json.
    let draft = validate_studio_snapshot(org_id, &raw_draft).await?;

    let draft_str = serde_json::to_string(&draft).unwrap_or_else(|_| "{}".to_owned());
    let eid = event_id as i64;
    let now = laravel::now();

    db::query!(
        "INSERT INTO event_brandings (event_id, template_slug, draft_json, istilah_json, created_at, updated_at)
         VALUES ({eid}, (SELECT jenis FROM events WHERE id = {eid}), {draft_str}::jsonb, '{{}}'::jsonb, {now}, {now})
         ON CONFLICT (event_id) DO UPDATE SET draft_json = EXCLUDED.draft_json, updated_at = EXCLUDED.updated_at"
    )
    .statement()
    .await
    .map_err(|e| BrandingError::Database(e.to_string()))?;

    Ok(draft)
}

pub async fn list_branding_revisions(event_id: u64) -> laravel::Result<Vec<EventBrandingRevision>> {
    EventBrandingRevision::query()
        .filter(EventBrandingRevision::event_id.eq(event_id))
        .order_by(EventBrandingRevision::versi.desc())
        .limit(20)
        .get()
        .await
}
