#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubdomainError {
    InvalidFormat,
    Reserved,
}

const RESERVED_SUBDOMAINS: &[&str] = &[
    // Platform & infrastructure
    "www",
    "app",
    "api",
    "admin",
    "administrator",
    "dashboard",
    "auth",
    "login",
    "masuk",
    "daftar",
    "logout",
    "keluar",
    "static",
    "assets",
    "cdn",
    "media",
    "files",
    "storage",
    "mail",
    "email",
    "smtp",
    "imap",
    "pop",
    "pop3",
    "mx",
    "ns1",
    "ns2",
    "dns",
    "ftp",
    "ssh",
    "vpn",
    "status",
    "docs",
    "doc",
    "help",
    "bantuan",
    "support",
    "suport",
    "info",
    "notifications",
    "noreply",
    "cs",
    "billing",
    "tagihan",
    "pay",
    "bayar",
    "webhook",
    "webhooks",
    "staging",
    "stage",
    "dev",
    "test",
    "testing",
    "demo",
    "beta",
    "alpha",
    "preview",
    "sandbox",
    "blog",
    "news",
    "berita",
    "legal",
    "syarat",
    "privasi",
    "terms",
    "privacy",
    "security",
    "keamanan",
    "abuse",
    "postmaster",
    "hostmaster",
    "webmaster",
    "root",
    "system",
    "sistem",
    "ranavault",
    "event",
    "events",
    "portal",
    "ticket",
    "tiket",
    "checkin",
    "check-in",
    // Banks, wallets & payment providers
    "bca",
    "bri",
    "bni",
    "mandiri",
    "bsi",
    "cimb",
    "btn",
    "danamon",
    "permata",
    "ocbc",
    "panin",
    "mega",
    "jenius",
    "jago",
    "seabank",
    "gopay",
    "ovo",
    "dana",
    "shopeepay",
    "linkaja",
    "qris",
    "midtrans",
    "xendit",
    "doku",
    "flip",
    "paypal",
    "stripe",
    // Government & major campuses
    "gov",
    "go",
    "mil",
    "kemdikbud",
    "kemendikbud",
    "kemenkes",
    "kemenkeu",
    "kominfo",
    "komdigi",
    "polri",
    "tni",
    "pajak",
    "djp",
    "bpjs",
    "ojk",
    "bi",
    "kpu",
    "bawaslu",
    "ui",
    "itb",
    "ugm",
    "its",
    "ipb",
    "unpad",
    "undip",
    "unair",
    "ub",
    "ums",
    "upi",
    "uny",
    "usu",
    "unhas",
    "telkom",
    "binus",
    // Major brands & messaging
    "google",
    "gmail",
    "youtube",
    "meta",
    "facebook",
    "instagram",
    "whatsapp",
    "wa",
    "telegram",
    "tiktok",
    "twitter",
    "apple",
    "microsoft",
    "github",
    "gitlab",
    "cloudflare",
    "laravel",
    "aws",
    "tokopedia",
    "shopee",
    "bukalapak",
    "blibli",
    "gojek",
    "grab",
    "traveloka",
];

pub fn validate_subdomain(raw: &str) -> Result<String, SubdomainError> {
    let normalized = raw.trim().to_ascii_lowercase();
    if RESERVED_SUBDOMAINS.contains(&normalized.as_str()) {
        return Err(SubdomainError::Reserved);
    }

    let len = normalized.len();
    if !(3..=40).contains(&len) {
        return Err(SubdomainError::InvalidFormat);
    }

    let bytes = normalized.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() || !bytes[len - 1].is_ascii_alphanumeric() {
        return Err(SubdomainError::InvalidFormat);
    }

    if normalized.contains("--") {
        return Err(SubdomainError::InvalidFormat);
    }

    if !bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
    {
        return Err(SubdomainError::InvalidFormat);
    }

    Ok(normalized)
}

pub fn generate_draft_subdomain() -> String {
    let token = laravel::str::random(8).to_ascii_lowercase();
    format!("draf-{token}")
}
