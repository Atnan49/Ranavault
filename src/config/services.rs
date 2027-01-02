use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct MailSenders {
    #[env("MAIL_FROM_INFO")]
    pub from_info: Option<String>,
    #[env("MAIL_FROM_SUPPORT")]
    pub from_support: Option<String>,
    #[env("MAIL_FROM_HELP")]
    pub from_help: Option<String>,
}

impl MailSenders {
    fn resolve(value: Option<&str>, fallback: &str) -> String {
        value
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or(fallback)
            .to_owned()
    }

    pub fn info_email(&self, fallback: &str) -> String {
        Self::resolve(self.from_info.as_deref(), fallback)
    }

    pub fn support_email(&self, fallback: &str) -> String {
        Self::resolve(self.from_support.as_deref(), fallback)
    }

    pub fn help_email(&self, fallback: &str) -> String {
        Self::resolve(self.from_help.as_deref(), fallback)
    }
}
