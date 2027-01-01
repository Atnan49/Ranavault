use laravel::config::Section;

#[derive(Clone, Debug, Section)]
pub struct Domains {
    #[env("APP_DOMAIN")]
    pub app_domain: Option<String>,
    #[env("PORTAL_BASE_DOMAIN")]
    pub portal_base_domain: Option<String>,
    #[env("TRUSTED_HOSTS")]
    pub trusted_hosts: Option<String>,
}

impl Domains {
    pub fn app_domain(&self) -> String {
        self.app_domain
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .expect("APP_DOMAIN must be set in environment")
            .to_ascii_lowercase()
    }

    pub fn portal_base_domain(&self) -> String {
        self.portal_base_domain
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .expect("PORTAL_BASE_DOMAIN must be set in environment")
            .to_ascii_lowercase()
    }

    pub fn extra_trusted_hosts(&self) -> Vec<String> {
        self.trusted_hosts
            .as_deref()
            .map(|raw| {
                raw.split(',')
                    .map(|value| value.trim().to_ascii_lowercase())
                    .filter(|value| !value.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }
}
