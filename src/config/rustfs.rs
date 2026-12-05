use laravel::config::Section;

#[derive(Clone, Section)]
pub struct RustFs {
    #[env("RUSTFS_WEBHOOK_TOKEN", required)]
    pub webhook_token: String,

    #[env("AWS_BUCKET", required)]
    pub bucket: String,
}
