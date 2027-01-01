use laravel::config::Section;

#[derive(Clone, Debug, Section)]
pub struct Domains {
    #[env("APP_DOMAIN")]
    pub app_domain: Option<String>,
    #[env("PORTAL_BASE_DOMAIN")]
    pub portal_base_domain: Option<String>,
}

impl Domains {
    pub fn app_domain(&self) -> String {
        self.app_domain
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or("ranavault.test")
            .trim()
            .to_ascii_lowercase()
    }

    pub fn portal_base_domain(&self) -> String {
        self.portal_base_domain
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .map(|value| value.trim().to_ascii_lowercase())
            .unwrap_or_else(|| self.app_domain())
    }
}
