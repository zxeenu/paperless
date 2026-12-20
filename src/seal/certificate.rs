use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

use p256::SecretKey;
use p256::ecdsa::signature::Signer as _;
use p256::ecdsa::{DerSignature, SigningKey};
use p256::elliptic_curve::Generate;
use p256::pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey, LineEnding};
use x509_cert::Certificate;
use x509_cert::builder::profile::BuilderProfile;
use x509_cert::builder::{Builder, CertificateBuilder};
use x509_cert::certificate::TbsCertificate;
use x509_cert::der::asn1::ObjectIdentifier;
use x509_cert::der::{Encode, EncodePem};
use x509_cert::ext::pkix::{BasicConstraints, ExtendedKeyUsage, KeyUsage, KeyUsages, SubjectKeyIdentifier};
use x509_cert::ext::{Extension, ToExtension};
use x509_cert::name::Name;
use x509_cert::serial_number::SerialNumber;
use x509_cert::spki::{AlgorithmIdentifierOwned, SubjectPublicKeyInfo, SubjectPublicKeyInfoRef};
use x509_cert::time::Validity;

use super::{SealProvider, SealSignature, Signing, error};

const ECDSA_WITH_SHA256: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.4.3.2");
/// `id-kp-documentSigning` (RFC 9336).
const DOCUMENT_SIGNING: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.3.36");

/// Signs with a P-256 key in a file, beside its certificate.
pub struct CertificateFiles {
    certificates: Vec<Certificate>,
    key: SigningKey,
}

impl CertificateFiles {
    pub fn load(certificate: &Path, key: &Path) -> laravel::Result<Self> {
        let read = |path: &Path| {
            fs::read_to_string(path)
                .map_err(|error| laravel::Error::msg(format!("The seal's {} can't be read: {error}", path.display())))
        };
        let certificates = Certificate::load_pem_chain(read(certificate)?.as_bytes()).map_err(error)?;
        // The error never quotes the file.
        let key = SecretKey::from_pkcs8_pem(&read(key)?)
            .map_err(|_| laravel::Error::msg(format!("{} isn't a P-256 key in PKCS#8 PEM.", key.display())))?;

        let public = key.public_key().to_public_key_der().map_err(error)?;
        let certified = certificates
            .first()
            .ok_or_else(|| laravel::Error::msg(format!("{} holds no certificate.", certificate.display())))?
            .tbs_certificate()
            .subject_public_key_info()
            .to_der()
            .map_err(error)?;
        if public.as_bytes() != certified {
            return Err(laravel::Error::msg(
                "The seal's key and certificate don't belong together.",
            ));
        }

        Ok(Self {
            certificates,
            key: SigningKey::from(&key),
        })
    }
}

impl SealProvider for CertificateFiles {
    fn certificates(&self) -> &[Certificate] {
        &self.certificates
    }

    fn sign<'a>(&'a self, message: &'a [u8]) -> Signing<'a> {
        Box::pin(async move {
            let signature: DerSignature = self.key.try_sign(message).map_err(error)?;

            Ok(SealSignature {
                algorithm: AlgorithmIdentifierOwned {
                    oid: ECDSA_WITH_SHA256,
                    parameters: None,
                },
                bytes: signature.as_bytes().to_vec(),
            })
        })
    }
}

/// Writes a new P-256 key, readable by its owner only, and a self-signed certificate for it naming
/// `name` and, if given, `organization`, in place of any files already there.
pub fn generate(
    certificate: &Path,
    key: &Path,
    name: &str,
    organization: Option<&str>,
    years: u32,
) -> laravel::Result<()> {
    let secret = SecretKey::generate();
    let certificate_pem = self_signed(&secret, name, organization, years)?;
    let key_pem = secret.to_pkcs8_pem(LineEnding::LF).map_err(error)?;

    write(key, key_pem.as_bytes(), 0o600)?;
    write(certificate, certificate_pem.as_bytes(), 0o644)
}

/// Written beside `path` and moved over it, so a failed write leaves the current file alone.
fn write(path: &Path, contents: &[u8], mode: u32) -> laravel::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = PathBuf::from(format!("{}.{}.new", path.display(), laravel::str::uuid()));
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&new)?
        .write_all(contents)?;
    fs::rename(&new, path)?;

    Ok(())
}

fn self_signed(key: &SecretKey, name: &str, organization: Option<&str>, years: u32) -> laravel::Result<String> {
    let mut subject = format!("CN={}", escaped(name));
    if let Some(organization) = organization {
        subject.push_str(&format!(",O={}", escaped(organization)));
    }
    let subject = Name::from_str(&subject).map_err(error)?;
    // Positive, and unlike any other: issuer and serial number name the certificate in a seal.
    let mut serial = *laravel::str::uuid().as_bytes();
    serial[0] = serial[0] & 0x7f | 0x40;

    let public = key.public_key().to_public_key_der().map_err(error)?;
    let builder = CertificateBuilder::new(
        DocumentSigning(subject),
        SerialNumber::new(&serial).map_err(error)?,
        Validity::from_now(Duration::from_secs(u64::from(years) * 365 * 24 * 60 * 60)).map_err(error)?,
        SubjectPublicKeyInfo::try_from(public.as_bytes()).map_err(error)?,
    )
    .map_err(error)?;

    builder
        .build::<_, DerSignature>(&SigningKey::from(key))
        .map_err(error)?
        .to_pem(LineEnding::LF)
        .map_err(error)
}

/// `value` with the characters a distinguished name gives meaning to escaped (RFC 4514).
fn escaped(value: &str) -> String {
    let mut escaped = String::new();
    for (index, character) in value.trim().chars().enumerate() {
        if matches!(character, ',' | '+' | '"' | '\\' | '<' | '>' | ';' | '=') || (index == 0 && character == '#') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// A self-signed certificate that may sign documents and nothing else.
struct DocumentSigning(Name);

impl BuilderProfile for DocumentSigning {
    fn get_issuer(&self, subject: &Name) -> Name {
        subject.clone()
    }

    fn get_subject(&self) -> Name {
        self.0.clone()
    }

    fn build_extensions(
        &self,
        key: SubjectPublicKeyInfoRef<'_>,
        _issuer_key: SubjectPublicKeyInfoRef<'_>,
        tbs: &TbsCertificate,
    ) -> x509_cert::builder::Result<Vec<Extension>> {
        let mut extensions = Vec::new();
        let subject = tbs.subject();
        let constraints = BasicConstraints {
            ca: false,
            path_len_constraint: None,
        };
        extensions.push(constraints.to_extension(subject, &extensions)?);
        extensions.push(
            KeyUsage(KeyUsages::DigitalSignature | KeyUsages::NonRepudiation).to_extension(subject, &extensions)?,
        );
        extensions.push(ExtendedKeyUsage(vec![DOCUMENT_SIGNING]).to_extension(subject, &extensions)?);
        extensions.push(SubjectKeyIdentifier::try_from(key)?.to_extension(subject, &extensions)?);

        Ok(extensions)
    }
}
