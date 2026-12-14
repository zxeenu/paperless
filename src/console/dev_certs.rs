use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

use laravel::console::{Console, command};

use crate::config::domains::Domains;

const CERTS_DIR: &str = "infra/dev/proxy/certs";
const CERT_FILE: &str = "infra/dev/proxy/certs/local.pem";
const KEY_FILE: &str = "infra/dev/proxy/certs/local-key.pem";

/// Create a locally trusted HTTPS certificate for the platform domain and its tenant subdomains.
#[command("dev:certs")]
async fn dev_certs(
    /// Replace an existing certificate.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    if !laravel::config().app.env.is_local() {
        console.error("dev:certs only runs in the local environment.");
        return Ok(1);
    }

    let domain = laravel::config().section::<Domains>().platform.to_lowercase();

    // Browsers reject a wildcard directly under a top-level name, such as `*.localhost`.
    if !domain.contains('.') {
        console.error(format!(
            "PLATFORM_DOMAIN is `{domain}`. Use a name with a dot, such as `paperless.localhost`, \
             so tenants can use its subdomains."
        ));
        return Ok(1);
    }

    if Path::new(CERT_FILE).exists() && !force {
        console.info(format!("{CERT_FILE} already exists. Pass --force to replace it."));
        return Ok(0);
    }

    // `mkcert -install` may ask for a sudo password, so it needs the terminal: laravel::process
    // closes the child's stdin.
    match Command::new("mkcert").arg("-install").status() {
        Ok(status) if status.success() => {}
        Ok(_) => {
            console.error("mkcert couldn't install its local certificate authority.");
            return Ok(1);
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            console.error(
                "mkcert isn't installed. See https://github.com/FiloSottile/mkcert#installation, \
                 e.g. `brew install mkcert` or `sudo apt install mkcert libnss3-tools`.",
            );
            return Ok(1);
        }
        Err(error) => return Err(error.into()),
    }

    std::fs::create_dir_all(CERTS_DIR)?;

    let status = Command::new("mkcert")
        .args(["-cert-file", CERT_FILE, "-key-file", KEY_FILE])
        .args([domain.clone(), format!("*.{domain}")])
        .status()?;

    if !status.success() {
        console.error("mkcert couldn't create the certificate.");
        return Ok(1);
    }

    console.success(format!(
        "Trusted certificate for {domain} and *.{domain} written to {CERTS_DIR}/."
    ));

    Ok(0)
}
