use laravel::config::Section;

#[derive(Clone, Section)]
pub struct TrustedProxies {
    /// Addresses or networks, such as `172.16.0.0/12`, whose `X-Forwarded-*` headers the app believes.
    #[env("TRUSTED_PROXIES", separator = ",")]
    pub proxies: Vec<String>,
}
