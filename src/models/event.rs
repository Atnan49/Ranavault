use laravel::model::model;
use laravel::time::Timestamp;
use laravel::time::civil::Date;

#[model]
pub struct Event {
    pub id: u64,
    pub organization_id: u64,
    pub subdomain: String,
    pub judul: String,
    #[default]
    pub status: String,
    #[default]
    pub jenis: String,
    pub deskripsi_singkat: Option<String>,
    pub jadwal_teks: Option<String>,
    pub lokasi: Option<String>,
    pub tanggal_mulai: Option<Date>,
    pub tanggal_selesai: Option<Date>,
    pub original_end_date: Option<Date>,
    #[default]
    pub grace_days: i32,
    #[default]
    pub mode_akses_peserta: String,
    #[default]
    pub subdomain_terpilih: bool,
    pub bank_nama: Option<String>,
    pub rekening_nomor: Option<String>,
    pub rekening_atas_nama: Option<String>,
    pub info_pembayaran: Option<String>,
    pub qris_media_id: Option<u64>,
    #[default]
    pub batas_bayar_jam: i32,
    #[default]
    pub paket: String,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Event {
    pub async fn find_published_by_subdomain(subdomain: &str) -> laravel::Result<Option<Self>> {
        let normalized = subdomain.trim().to_ascii_lowercase();

        Self::first_where(Self::subdomain.eq(&normalized) & Self::status.eq("terbit")).await
    }

    pub async fn find_public_by_subdomain(subdomain: &str) -> laravel::Result<Option<Self>> {
        let normalized = subdomain.trim().to_ascii_lowercase();

        Self::first_where(
            Self::subdomain.eq(&normalized)
                & (Self::status.eq("terbit") | Self::status.eq("selesai")),
        )
        .await
    }
}
