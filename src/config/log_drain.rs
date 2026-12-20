use laravel::config::Section;

/// Where `logs:drain` copies log files from, and how long the bucket keeps them.
#[derive(Clone, Section)]
pub struct LogDrain {
    /// The folder of log files to copy, and its subfolders one level down: `storage/logs` for one
    /// process, or a folder holding each service's (production mounts them under
    /// `storage/drain/<service>`).
    #[env("LOG_DRAIN_SOURCE", default = "storage/logs")]
    pub source: String,
    /// Days the bucket keeps a day's log file, counted from its date; `0` keeps them all.
    #[env("LOG_DRAIN_DAYS", default = 90)]
    pub days: u32,
}
