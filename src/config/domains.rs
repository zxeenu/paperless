use laravel::config::Section;

#[derive(Clone, Section)]
pub struct Domains {
    #[env("PLATFORM_DOMAIN", required)]
    pub platform: String,
}

impl Domains {
    /// Whether `host` is the platform's own domain.
    pub fn is_platform(&self, host: &str) -> bool {
        host.eq_ignore_ascii_case(&self.platform)
    }
}
