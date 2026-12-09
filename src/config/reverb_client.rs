use laravel::config::Section;

/// Where browsers reach Reverb. Read at runtime rather than built into the frontend, so one
/// image serves any domain.
#[derive(Clone, Section)]
pub struct ReverbClient {
    #[env("REVERB_APP_KEY", default = "")]
    pub key: String,

    /// The public host, which may differ from `REVERB_HOST`, the address the server uses.
    #[env("REVERB_PUBLIC_HOST", default = "ws.paperless.localhost")]
    pub host: String,

    #[env("REVERB_PUBLIC_PORT", default = 443)]
    pub port: u16,

    #[env("REVERB_PUBLIC_SCHEME", default = "https")]
    pub scheme: String,
}
