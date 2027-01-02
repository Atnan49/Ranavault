use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Order {
    pub id: u64,
    pub organization_id: u64,
    pub event_id: Option<u64>,
    pub created_by_user_id: Option<u64>,
    pub kode: String,
    pub paket: String,
    pub jumlah: i32,
    #[default]
    pub status: String,
    pub is_production: bool,
    pub bayar_url: Option<String>,
    pub midtrans_transaction_id: Option<String>,
    pub metode_bayar: Option<String>,
    pub kedaluwarsa_pada: Timestamp,
    pub dibayar_pada: Option<Timestamp>,
    pub berlaku_sampai: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paket {
    PerEvent,
    Tahunan,
}

impl Paket {
    pub const ALL: [Self; 2] = [Self::PerEvent, Self::Tahunan];

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|paket| paket.as_str() == raw)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::PerEvent => "per_event",
            Self::Tahunan => "tahunan",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PerEvent => "Paket Per event",
            Self::Tahunan => "Paket Organisasi (1 tahun)",
        }
    }

    pub fn harga(self) -> i32 {
        match self {
            Self::PerEvent => 99_000,
            Self::Tahunan => 699_000,
        }
    }
}
