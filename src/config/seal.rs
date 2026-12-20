use laravel::config::Section;

/// What seals signed copies (see [`crate::seal`]).
#[derive(Clone, Section)]
pub struct Seal {
    /// `off` leaves signed copies unsealed; `certificate` seals them with the certificate and key
    /// in the files below.
    #[env("SEAL_PROVIDER", default = "off")]
    pub provider: String,
    /// The certificate, as PEM, followed by any that issued it.
    #[env("SEAL_CERTIFICATE", default = "storage/seal/certificate.pem")]
    pub certificate: String,
    /// The certificate's private key (P-256, PKCS#8 PEM). Needed wherever signed
    /// copies are made: the queue worker, and the app for a person's Retry.
    #[env("SEAL_KEY", default = "storage/seal/key.pem")]
    pub key: String,
}
