use laravel::config::Section;

/// The malware scanner (clamd) that checks every upload before anyone can use it.
#[derive(Clone, Section)]
pub struct ClamAv {
    /// clamd's `host:port`, such as `clamav:3310`. Without it, uploads aren't scanned outside
    /// production; in production they wait, unusable, until a scanner is configured.
    #[env("CLAMAV_ADDRESS")]
    pub address: Option<String>,

    /// How long one scan may take before it counts as failed.
    #[env("CLAMAV_TIMEOUT_SECONDS", default = 60)]
    pub timeout_seconds: u64,

    /// How long an infected file is kept in quarantine before it's deleted.
    #[env("QUARANTINE_RETENTION_DAYS", default = 30)]
    pub quarantine_retention_days: i64,
}
