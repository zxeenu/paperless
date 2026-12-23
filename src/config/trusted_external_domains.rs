use laravel::config::Section;

// Split by hand: the framework's `separator` can't be combined with `required`.
#[derive(Clone, Section)]
pub struct TrustedExternalDomains {
    #[env("TRUSTED_EXTERNAL_DOMAINS", required)]
    pub domains: String,
}

impl TrustedExternalDomains {
    /// Each domain listed, trimmed, without empty entries.
    pub fn list(&self) -> impl Iterator<Item = &str> {
        self.domains
            .split(',')
            .map(str::trim)
            .filter(|domain| !domain.is_empty())
    }

    pub fn contains(&self, host: &str) -> bool {
        self.list().any(|domain| domain.eq_ignore_ascii_case(host))
    }
}
