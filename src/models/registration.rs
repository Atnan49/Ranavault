use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Registration {
    pub id: u64,
    pub event_id: u64,
    pub category_id: u64,
    pub participant_id: Option<u64>,
    pub idempotency_key: String,
    pub nomor_pendaftaran: Option<String>,
    pub status_token: Option<String>,
    pub nama: String,
    pub email: String,
    pub whatsapp: Option<String>,
    pub asal_instansi: Option<String>,
    #[default]
    pub status: String,
    pub harga_saat_daftar: i32,
    #[default]
    pub kode_unik: i32,
    #[default]
    pub persetujuan_data: bool,
    #[default]
    pub di_bawah_umur: bool,
    #[default]
    pub persetujuan_wali: bool,
    pub nama_wali: Option<String>,
    pub catatan_panitia: Option<String>,
    pub kedaluwarsa_pada: Timestamp,
    pub bukti_diunggah_pada: Option<Timestamp>,
    pub kuota_dilepas_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
