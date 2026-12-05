use laravel::config::Section;

#[derive(Clone, Section)]
pub struct TrustedExternalDomains {
    #[env("TRUSTED_EXTERNAL_DOMAINS", required)]
    pub domains: String,
}

impl TrustedExternalDomains {
    pub fn contains(&self, host: &str) -> bool {
        self.domains
            .split(',')
            .map(str::trim)
            .any(|domain| domain.eq_ignore_ascii_case(host))
    }
}
