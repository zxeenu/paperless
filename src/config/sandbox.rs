use laravel::config::Section;

/// Limits on the separate process that parses uploaded files, so a crafted file can't crash,
/// exhaust or exploit the queue worker.
#[derive(Clone, Section)]
pub struct Sandbox {
    /// `process` runs the checks in a limited child process; `off` runs them in the worker
    /// itself, for the tests.
    #[env("UPLOAD_SANDBOX", default = "process")]
    pub mode: String,

    /// The most memory the child process may use.
    #[env("UPLOAD_SANDBOX_MEMORY_MB", default = 1024)]
    pub memory_mb: u64,

    /// The most CPU time, and the longest wall-clock time, one check may take.
    #[env("UPLOAD_SANDBOX_SECONDS", default = 30)]
    pub seconds: u64,
}
