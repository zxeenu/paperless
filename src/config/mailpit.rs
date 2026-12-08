use laravel::config::Section;

/// Where the `mailpit` mailer sends, for reading email locally.
#[derive(Clone, Section)]
pub struct Mailpit {
    /// Mailpit's web address, whose send API takes each email.
    #[env("MAILPIT_URL", default = "http://127.0.0.1:8025")]
    pub url: String,
}
