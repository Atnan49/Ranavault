use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Clone, Section)]
pub struct Midtrans {
    #[env("MIDTRANS_SERVER_KEY")]
    pub server_key: Option<String>,
    #[env("MIDTRANS_IS_PRODUCTION", default = false)]
    pub is_production: bool,
}

impl Midtrans {
    pub fn server_key(&self) -> Option<&str> {
        self.server_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty() && !(self.is_production && key.starts_with("SB-")))
    }

    pub fn snap_url(&self) -> &'static str {
        if self.is_production {
            "https://app.midtrans.com/snap/v1/transactions"
        } else {
            "https://app.sandbox.midtrans.com/snap/v1/transactions"
        }
    }

    pub fn api_url(&self) -> &'static str {
        if self.is_production {
            "https://api.midtrans.com"
        } else {
            "https://api.sandbox.midtrans.com"
        }
    }
}
