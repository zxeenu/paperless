use std::path::Path;

use laravel::console::{Console, command};

use crate::config::seal::Seal as SealConfig;
use crate::seal::{self, Signer, WARN_DAYS};

/// Makes the key and self-signed certificate that seal signed copies, at `SEAL_KEY` and
/// `SEAL_CERTIFICATE`, unless they're already there. Copies sealed before carry their own
/// certificate, so replacing it doesn't affect them.
#[command("seal:generate")]
async fn seal_generate(
    /// Who the seal names; the app's name if left out.
    #[arg(long)]
    name: Option<String>,
    /// The legal entity behind it, added to the certificate.
    #[arg(long)]
    organization: Option<String>,
    /// How long the certificate is valid, from 1 to 30 years.
    #[arg(long, default_value_t = 10)]
    years: u32,
    /// Delete the current key and certificate and make new ones.
    #[arg(long)]
    replace: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let config = laravel::config().section::<SealConfig>().clone();
    let name = name.unwrap_or_else(|| laravel::config().app.name.clone());
    if name.trim().is_empty() || !(1..=30).contains(&years) {
        console.error("Give a name, and a number of years from 1 to 30.");
        return Ok(1);
    }

    let (certificate, key) = (Path::new(&config.certificate), Path::new(&config.key));
    match (certificate.exists(), key.exists()) {
        _ if replace => {}
        (false, false) => {}
        (true, true) => {
            console.info("The seal's certificate and key are already there. `--replace` makes new ones.");
            return Ok(0);
        }
        (has_certificate, _) => {
            let (found, missing) = if has_certificate {
                (certificate, key)
            } else {
                (key, certificate)
            };
            console.error(format!(
                "{} is there without {}. Put the missing file back, or pass --replace to make both again.",
                found.display(),
                missing.display()
            ));
            return Ok(1);
        }
    }

    seal::generate(certificate, key, &name, organization.as_deref(), years)?;
    console.success(format!(
        "Wrote {} and its private key, {}.",
        certificate.display(),
        key.display()
    ));
    if config.provider.trim() != "certificate" {
        console.info("Set SEAL_PROVIDER=certificate to seal signed copies with them.");
    }

    Ok(0)
}

/// Shows what seals signed copies, and checks that it can: the key belongs to the certificate, and
/// the certificate is valid and not about to expire.
#[command("seal:check")]
async fn seal_check(console: &mut Console) -> laravel::Result<u8> {
    let signer = match seal::provider() {
        Ok(None) => {
            console.info("Signed copies aren't sealed: SEAL_PROVIDER is off.");
            return Ok(0);
        }
        Ok(Some(provider)) => Signer::of(provider.as_ref())?,
        Err(error) => {
            console.error(format!("{error}"));
            return Ok(1);
        }
    };

    console.info(format!("Sealed by {}", signer.name));
    console.info(format!("Certificate SHA-256 {}", signer.fingerprint));
    console.info(format!("Valid from {} to {}", signer.valid_from, signer.valid_until));
    if let Err(error) = signer.ensure_valid() {
        console.error(format!("{error}"));
        return Ok(1);
    }
    if signer.days_left() < WARN_DAYS {
        console.warn(format!("It expires in {} day(s).", signer.days_left()));
    }
    console.success("Signed copies can be sealed.");

    Ok(0)
}
