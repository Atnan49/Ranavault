use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrgRole {
    Pemilik,
    AdminEvent,
    Verifikator,
    PetugasCheckIn,
}

impl OrgRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pemilik => "pemilik",
            Self::AdminEvent => "admin_event",
            Self::Verifikator => "verifikator",
            Self::PetugasCheckIn => "petugas_check_in",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "pemilik" => Some(Self::Pemilik),
            "admin_event" => Some(Self::AdminEvent),
            "verifikator" => Some(Self::Verifikator),
            "petugas_check_in" => Some(Self::PetugasCheckIn),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Pemilik => "Pemilik",
            Self::AdminEvent => "Admin event",
            Self::Verifikator => "Verifikator",
            Self::PetugasCheckIn => "Petugas check-in",
        }
    }
}

#[model]
pub struct OrganizationMember {
    pub id: u64,
    pub organization_id: u64,
    pub user_id: u64,
    pub peran: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl OrganizationMember {
    pub fn role(&self) -> Option<OrgRole> {
        OrgRole::parse(&self.peran)
    }
}
