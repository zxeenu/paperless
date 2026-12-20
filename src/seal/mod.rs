//! The seal on a signed copy: a PAdES signature in Paperless's name over the whole finished file, so
//! a PDF reader shows whether it was changed since. It says where the copy came from, not who
//! approved it; that's the audit trail's part.
//!
//! The PDF is only ever parsed in the sandbox, which leaves an empty [`Slot`] in it. The worker,
//! which holds the key, hashes the bytes around the slot and fills it in without parsing
//! anything.
//!
//! Whoever signs is a [`SealProvider`], chosen by `SEAL_PROVIDER`: a certificate and key in files
//! for now. A trusted issuer's signing service is another one, added in [`provider`].

mod certificate;
mod cms;
mod slot;

use std::pin::Pin;

use laravel::time::Timestamp;
use sha2::{Digest, Sha256};
use x509_cert::Certificate;
use x509_cert::der::Encode;
use x509_cert::spki::AlgorithmIdentifierOwned;

use crate::config::seal::Seal as SealConfig;
use crate::ops;
use crate::telegram::escape;

pub use certificate::{CertificateFiles, generate};
pub use slot::{Slot, add_slot, fill};

/// How long before the certificate expires the ops group starts hearing about it.
pub const WARN_DAYS: i64 = 30;

pub type Signing<'a> = Pin<Box<dyn Future<Output = laravel::Result<SealSignature>> + Send + 'a>>;

/// Something that can sign as Paperless.
pub trait SealProvider: Send + Sync {
    /// The signer's certificate, then any that issued it.
    fn certificates(&self) -> &[Certificate];

    /// Signs `message`, hashing it with SHA-256. A service that takes a hash is sent only that.
    fn sign<'a>(&'a self, message: &'a [u8]) -> Signing<'a>;
}

pub struct SealSignature {
    pub algorithm: AlgorithmIdentifierOwned,
    pub bytes: Vec<u8>,
}

/// The configured provider, or `None` when signed copies aren't sealed. Read each time, so a new
/// certificate is used without restarting the worker.
pub fn provider() -> laravel::Result<Option<Box<dyn SealProvider>>> {
    let config = laravel::config().section::<SealConfig>().clone();

    match config.provider.trim() {
        "off" => Ok(None),
        "certificate" => Ok(Some(Box::new(CertificateFiles::load(
            config.certificate.as_ref(),
            config.key.as_ref(),
        )?))),
        other => Err(laravel::Error::msg(format!(
            "SEAL_PROVIDER is `{other}`; use `off` or `certificate`."
        ))),
    }
}

/// The certificate a provider signs with, in words.
#[derive(Clone, Debug)]
pub struct Signer {
    pub name: String,
    /// The certificate's SHA-256 fingerprint.
    pub fingerprint: String,
    pub valid_from: Timestamp,
    pub valid_until: Timestamp,
}

impl Signer {
    pub fn of(provider: &dyn SealProvider) -> laravel::Result<Self> {
        let certificate = provider
            .certificates()
            .first()
            .ok_or_else(|| laravel::Error::msg("The seal has no certificate."))?;
        let tbs = certificate.tbs_certificate();
        let moment = |time: &x509_cert::time::Time| {
            Timestamp::from_second(time.to_unix_duration().as_secs().cast_signed()).map_err(laravel::Error::from)
        };
        let names = tbs.subject().common_name().map_err(error)?;

        Ok(Self {
            name: names.map_or_else(|| tbs.subject().to_string(), |name| name.value().to_string()),
            fingerprint: hex(&Sha256::digest(certificate.to_der().map_err(error)?)),
            valid_from: moment(&tbs.validity().not_before)?,
            valid_until: moment(&tbs.validity().not_after)?,
        })
    }

    /// Refuses to sign outside the certificate's dates: readers would show the seal as invalid.
    pub fn ensure_valid(&self) -> laravel::Result<()> {
        let now = Timestamp::now();
        if now < self.valid_from || now > self.valid_until {
            return Err(laravel::Error::msg(format!(
                "The seal's certificate is only valid from {} to {}.",
                self.valid_from, self.valid_until
            )));
        }

        Ok(())
    }

    pub fn days_left(&self) -> i64 {
        (self.valid_until.as_second() - Timestamp::now().as_second()).div_euclid(24 * 60 * 60)
    }
}

/// Tells the ops group when the seal can't be used, or its certificate expires within
/// [`WARN_DAYS`]. Quiet when signed copies aren't sealed.
pub async fn alert_problems() -> laravel::Result<()> {
    let signer = provider().and_then(|provider| {
        provider
            .map(|provider| {
                let signer = Signer::of(provider.as_ref())?;
                signer.ensure_valid()?;
                Ok(signer)
            })
            .transpose()
    });

    match signer {
        Ok(Some(signer)) if signer.days_left() < WARN_DAYS => {
            ops::alert(
                "seal-expiring",
                &format!(
                    "⚠️ <b>The seal's certificate expires in {} day(s)</b>, and signed copies can't be made after that. Replace it with <code>seal:generate --replace</code>.",
                    signer.days_left()
                ),
            )
            .await
        }
        Ok(_) => Ok(()),
        Err(error) => {
            ops::alert(
                "seal-broken",
                &format!(
                    "🚨 <b>Signed copies can't be sealed</b>, so none can be made.\n<code>{}</code>\nSee <code>seal:check</code> on the server.",
                    escape(&error.to_string())
                ),
            )
            .await
        }
    }
}

fn error(error: impl std::fmt::Display) -> laravel::Error {
    laravel::Error::msg(format!("The seal: {error}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
