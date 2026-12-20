//! The seal on signed copies, checked as a PDF reader would: by the byte range, the hash and the
//! signature, not by the code that made it.

use std::path::{Path, PathBuf};

use app::sandbox::Inspector;
use app::seal::{self, CertificateFiles, Signer, Slot};
use app::signing::audit_trail::Trail;
use app::signing::{TrailPages, make_copy};
use app::testing::{pdf, pdf_with_active_content};
use cms::content_info::ContentInfo;
use cms::signed_data::{SignedData, SignerInfo};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use lopdf::{Object, dictionary};
use p256::ecdsa::signature::Verifier as _;
use p256::ecdsa::{DerSignature, VerifyingKey};
use p256::pkcs8::DecodePublicKey as _;
use sha2::{Digest, Sha256};
use x509_cert::der::asn1::OctetString;
use x509_cert::der::{Decode, Encode, SliceReader};

/// A folder of its own for a test's certificate, removed first.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("paperless-seal-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn made_in(folder: &Path, name: &str) -> CertificateFiles {
    let (certificate, key) = (folder.join("certificate.pem"), folder.join("key.pem"));
    seal::generate(&certificate, &key, name, Some("Eggbase, Ltd"), 1).unwrap();
    CertificateFiles::load(&certificate, &key).unwrap()
}

fn trail() -> TrailPages {
    TrailPages::Drawn(Trail {
        title: "Audit trail".into(),
        subtitle: "How it was approved".into(),
        sections: Vec::new(),
        footer: "Paperless".into(),
        language: "en".into(),
        rtl: false,
    })
}

async fn sealed(pdf: &[u8], provider: &CertificateFiles) -> laravel::Result<Vec<u8>> {
    let signer = Signer::of(provider)?;
    let slot = Slot::new(&signer.name, &Timestamp::now());
    let sandbox = Inspector::process(
        env!("CARGO_BIN_EXE_paperless"),
        512 * 1024 * 1024,
        std::time::Duration::from_secs(20),
    );
    let copy = sandbox.sign(pdf, &[], &[], &trail(), Some(&slot)).await?;

    seal::fill(copy, &slot, provider).await
}

/// The only signature dictionary in `pdf` with a value.
fn signature(pdf: &lopdf::Document) -> lopdf::Dictionary {
    let catalog = pdf.catalog().unwrap();
    let form = catalog.get(b"AcroForm").unwrap().as_dict().unwrap();
    let mut signatures = form
        .get(b"Fields")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|field| {
            let field = pdf.get_dictionary(field.as_reference().unwrap()).unwrap();
            let value = field.get(b"V").ok()?.as_reference().ok()?;
            pdf.get_dictionary(value).ok().cloned()
        });
    let signature = signatures.next().expect("the seal");
    assert!(signatures.next().is_none(), "one signature");
    signature
}

/// Whether the seal in `bytes` holds: it covers the whole file, the file matches the hash that was
/// signed, and the certificate's key signed it.
fn holds(bytes: &[u8]) -> bool {
    let pdf = lopdf::Document::load_mem(bytes).expect("it opens");
    let signature = signature(&pdf);
    let range: Vec<usize> = signature
        .get(b"ByteRange")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|number| number.as_i64().unwrap() as usize)
        .collect();
    let contents = signature.get(b"Contents").unwrap().as_str().unwrap();
    assert_eq!(range[0], 0);
    assert_eq!(range[2] + range[3], bytes.len(), "nothing after what's signed");
    assert_eq!(
        range[2] - range[1],
        2 * contents.len() + 2,
        "only the signature is left out"
    );

    // Zeros follow the signature.
    let mut reader = SliceReader::new(contents).unwrap();
    let message = ContentInfo::decode(&mut reader).unwrap();
    let data: SignedData = message.content.decode_as().unwrap();
    let certificates = data.certificates.unwrap();
    let cms::cert::CertificateChoices::Certificate(certificate) = certificates.0.get(0).unwrap() else {
        panic!("a certificate");
    };
    let info: &SignerInfo = data.signer_infos.0.get(0).unwrap();
    let attributes = info.signed_attrs.as_ref().unwrap();
    let digest: OctetString = attributes
        .iter()
        .find(|attribute| attribute.oid.to_string() == "1.2.840.113549.1.9.4")
        .unwrap()
        .values
        .get(0)
        .unwrap()
        .decode_as()
        .unwrap();

    let key = certificate
        .tbs_certificate()
        .subject_public_key_info()
        .to_der()
        .unwrap();
    let signed = VerifyingKey::from_public_key_der(&key)
        .unwrap()
        .verify(
            &attributes.to_der().unwrap(),
            &DerSignature::from_bytes(info.signature.as_bytes()).unwrap(),
        )
        .is_ok();
    let actual = Sha256::new()
        .chain_update(&bytes[..range[1]])
        .chain_update(&bytes[range[2]..])
        .finalize();

    signed && digest.as_bytes() == &actual[..]
}

#[laravel::test]
async fn a_sealed_copy_verifies_and_any_change_breaks_it(_app: Application) -> laravel::Result<()> {
    let provider = made_in(&folder("verifies"), "Paperless");

    let copy = sealed(&pdf(), &provider).await?;

    assert!(holds(&copy));
    let title = copy.windows(9).rposition(|window| window == b"/Contents").unwrap();
    for position in [10, title - 200, copy.len() - 8] {
        let mut changed = copy.clone();
        changed[position] ^= 1;
        let range_and_signature = std::panic::catch_unwind(|| holds(&changed));
        assert!(!range_and_signature.unwrap_or(false), "a change at {position} shows");
    }

    Ok(())
}

#[laravel::test]
async fn a_document_with_a_form_and_an_old_signature_gets_only_the_seal(_app: Application) -> laravel::Result<()> {
    let provider = made_in(&folder("form"), "އެގްބޭސް");
    let mut document = lopdf::Document::load_mem(&pdf_with_active_content()).unwrap();
    let old = document.add_object(dictionary! { "Type" => "Sig", "Contents" => Object::string_literal("old") });
    let field = document.add_object(dictionary! {
        "FT" => "Sig", "T" => Object::string_literal("Earlier"), "V" => old,
    });
    let catalog = document.trailer.get(b"Root").unwrap().as_reference().unwrap();
    let form = document.add_object(dictionary! { "Fields" => vec![field.into()] });
    document.get_dictionary_mut(catalog).unwrap().set("AcroForm", form);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes)?;

    let copy = sealed(&bytes, &provider).await?;

    assert!(holds(&copy));
    let copy = lopdf::Document::load_mem(&copy).unwrap();
    let name = signature(&copy).get(b"Name").unwrap().clone();
    assert_eq!(lopdf::decode_text_string(&name).unwrap(), "އެގްބޭސް");
    let fields = copy.catalog().unwrap().get(b"AcroForm").unwrap().as_dict().unwrap();
    assert_eq!(fields.get(b"Fields").unwrap().as_array().unwrap().len(), 2);

    Ok(())
}

#[laravel::test]
async fn the_key_is_private_and_must_belong_to_the_certificate(_app: Application) -> laravel::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let (one, other) = (folder("one"), folder("other"));
    let signer = Signer::of(&made_in(&one, "Paperless, \"Ltd\" + Co"))?;
    made_in(&other, "Paperless");

    assert_eq!(signer.name, "Paperless, \"Ltd\" + Co");
    assert!((364..=365).contains(&signer.days_left()));
    assert_eq!(
        std::fs::metadata(one.join("key.pem"))?.permissions().mode() & 0o777,
        0o600
    );
    assert!(CertificateFiles::load(&one.join("certificate.pem"), &other.join("key.pem")).is_err());

    Ok(())
}

fn configured_folder() -> PathBuf {
    std::env::temp_dir().join(format!("paperless-seal-configured-{}", std::process::id()))
}

fn with_seal() -> Application {
    app::testing::configure()
        .with_envs([
            ("SEAL_PROVIDER", "certificate"),
            (
                "SEAL_CERTIFICATE",
                configured_folder().join("certificate.pem").to_str().unwrap(),
            ),
            ("SEAL_KEY", configured_folder().join("key.pem").to_str().unwrap()),
        ])
        .create()
}

#[laravel::test(app = with_seal)]
async fn the_commands_make_what_seals_copies(app: Application) -> laravel::Result<()> {
    let _ = std::fs::remove_dir_all(configured_folder());

    // Meant to be sealed but can't be: an error, never an unsealed copy.
    app.command("seal:check").await.assert_failed();
    assert!(make_copy(&pdf(), &[], &[], &trail()).await.is_err());

    app.command("seal:generate --name Paperless").await.assert_successful();
    let key = configured_folder().join("key.pem");
    let first = std::fs::read(&key)?;
    app.command("seal:generate").await.assert_successful();
    assert_eq!(std::fs::read(&key)?, first, "running it again keeps the key");

    app.command("seal:generate --name Paperless --replace")
        .await
        .assert_successful();
    assert_ne!(std::fs::read(&key)?, first);
    assert_eq!(
        std::fs::read_dir(configured_folder())?.count(),
        2,
        "the old files are gone"
    );

    // Half of the pair: not guessed at.
    std::fs::remove_file(&key)?;
    app.command("seal:generate").await.assert_failed();
    app.command("seal:generate --name Paperless --replace")
        .await
        .assert_successful();
    app.command("seal:check").await.assert_successful();

    let (copy, signer) = make_copy(&pdf(), &[], &[], &trail()).await?;
    assert!(holds(&copy));
    assert_eq!(signer.expect("a signer").name, "Paperless");

    Ok(())
}

#[laravel::test]
async fn without_a_provider_copies_arent_sealed(app: Application) -> laravel::Result<()> {
    app.command("seal:check").await.assert_successful();

    let (copy, signer) = make_copy(&pdf(), &[], &[], &trail()).await?;

    assert!(signer.is_none());
    let copy = lopdf::Document::load_mem(&copy).unwrap();
    assert!(copy.catalog().unwrap().get(b"AcroForm").is_err());

    Ok(())
}
