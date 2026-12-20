use ::cms::cert::{CertificateChoices, IssuerAndSerialNumber};
use ::cms::content_info::{CmsVersion, ContentInfo};
use ::cms::signed_data::{EncapsulatedContentInfo, SignedData, SignerIdentifier, SignerInfo};
use sha2::{Digest, Sha256};
use x509_cert::attr::{Attribute, Attributes};
use x509_cert::der::asn1::{ObjectIdentifier, OctetString, SetOfVec};
use x509_cert::der::{Any, Encode};
use x509_cert::spki::AlgorithmIdentifierOwned;

use super::{SealProvider, error};

const DATA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.1");
const SIGNED_DATA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.7.2");
const CONTENT_TYPE: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.3");
const MESSAGE_DIGEST: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.4");
const SIGNING_CERTIFICATE_V2: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.2.47");
const SHA256: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.16.840.1.101.3.4.2.1");

/// A detached CMS signature over content whose SHA-256 is `digest`, as PAdES baseline (B-B) wants
/// it: the certificate's own hash is signed too, and the time isn't (it's in the PDF's `/M`).
pub async fn detached(digest: &[u8], provider: &dyn SealProvider) -> laravel::Result<Vec<u8>> {
    let certificates = provider.certificates();
    let signer = certificates
        .first()
        .ok_or_else(|| laravel::Error::msg("The seal has no certificate."))?;

    let attributes = signed_attributes(digest, &Sha256::digest(signer.to_der().map_err(error)?)).map_err(error)?;
    let signature = provider.sign(&attributes.to_der().map_err(error)?).await?;

    let sha256 = AlgorithmIdentifierOwned {
        oid: SHA256,
        parameters: None,
    };
    let assemble = || {
        let tbs = signer.tbs_certificate();
        let info = SignerInfo {
            version: CmsVersion::V1,
            sid: SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
                issuer: tbs.issuer().clone(),
                serial_number: tbs.serial_number().clone(),
            }),
            digest_alg: sha256.clone(),
            signed_attrs: Some(attributes),
            signature_algorithm: signature.algorithm,
            signature: OctetString::new(signature.bytes)?,
            unsigned_attrs: None,
        };
        let data = SignedData {
            version: CmsVersion::V1,
            digest_algorithms: vec![sha256.clone()].try_into()?,
            encap_content_info: EncapsulatedContentInfo {
                econtent_type: DATA,
                econtent: None,
            },
            certificates: Some(
                certificates
                    .iter()
                    .cloned()
                    .map(CertificateChoices::Certificate)
                    .collect::<Vec<_>>()
                    .try_into()?,
            ),
            crls: None,
            signer_infos: vec![info].try_into()?,
        };

        ContentInfo {
            content_type: SIGNED_DATA,
            content: Any::encode_from(&data)?,
        }
        .to_der()
    };

    assemble().map_err(error)
}

fn signed_attributes(digest: &[u8], certificate_digest: &[u8]) -> x509_cert::der::Result<Attributes> {
    let attribute = |oid, value: Any| {
        Ok::<_, x509_cert::der::Error>(Attribute {
            oid,
            values: SetOfVec::try_from(vec![value])?,
        })
    };
    // SigningCertificateV2 { certs: [ESSCertIDv2 { certHash }] }, SHA-256 being its default hash.
    let certificate = vec![vec![OctetString::new(certificate_digest)?]];

    SetOfVec::try_from(vec![
        attribute(CONTENT_TYPE, Any::encode_from(&DATA)?)?,
        attribute(MESSAGE_DIGEST, Any::encode_from(&OctetString::new(digest)?)?)?,
        attribute(SIGNING_CERTIFICATE_V2, Any::encode_from(&vec![certificate])?)?,
    ])
}
