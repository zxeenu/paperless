use laravel::config::Section;

#[derive(Clone, Section)]
pub struct RustFs {
    #[env("RUSTFS_WEBHOOK_TOKEN", required)]
    pub webhook_token: String,

    #[env("AWS_BUCKET", required)]
    pub bucket: String,

    /// RustFS's web console, linked for platform admins in local development.
    #[env("RUSTFS_CONSOLE_URL", default = "http://127.0.0.1:9003/rustfs/console/")]
    pub console_url: String,
}
