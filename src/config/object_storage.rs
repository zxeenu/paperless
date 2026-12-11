use laravel::config::Section;

/// The S3 bucket's connection details, as the framework's `s3` disk reads them, for signing
/// download links with response headers of our choosing.
#[derive(Clone, Section)]
pub struct ObjectStorage {
    #[env("AWS_ACCESS_KEY_ID")]
    pub access_key_id: Option<String>,
    #[env("AWS_SECRET_ACCESS_KEY")]
    pub secret_access_key: Option<String>,
    #[env("AWS_DEFAULT_REGION", default = "us-east-1")]
    pub region: String,
    #[env("AWS_BUCKET", required)]
    pub bucket: String,
    #[env("AWS_ENDPOINT_URL_S3")]
    pub endpoint: Option<String>,
    #[env("AWS_USE_PATH_STYLE_ENDPOINT", default = false)]
    pub path_style: bool,
}
