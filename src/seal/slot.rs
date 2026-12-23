use laravel::time::Timestamp;
use lopdf::{Dictionary, Document, Object, ObjectId, StringFormat, dictionary};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{SealProvider, cms};
use crate::digest::hex;

/// Room for the signature: one with a certificate takes about 1 KB, and one with an issuer's chain
/// and a timestamp several times that.
const CONTENTS_BYTES: usize = 16 * 1024;

/// Stands in for each length in `/ByteRange`, as wide as any they're replaced with.
const LENGTH_PLACEHOLDER: i64 = 9_999_999_999;

/// The place a signed copy keeps for its seal.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Slot {
    /// Random bytes, as hex, at the start of the empty signature: how the slot is found again,
    /// which nothing in the document could have known to imitate.
    marker: String,
    /// Who the seal says signed, in the PDF's `/Name`.
    signer: String,
    /// When, in the PDF's `/M`.
    at: String,
}

impl Slot {
    pub fn new(signer: &str, at: &Timestamp) -> Self {
        let marker = [*laravel::str::uuid().as_bytes(), *laravel::str::uuid().as_bytes()].concat();

        Self {
            marker: hex(&marker).to_uppercase(),
            signer: signer.to_string(),
            at: at.strftime("D:%Y%m%d%H%M%SZ").to_string(),
        }
    }

    /// The empty signature as the file holds it, up to its zeros.
    fn opening(&self) -> String {
        let length = LENGTH_PLACEHOLDER;
        format!("/ByteRange[0 {length} {length} {length}]/Contents<{}", self.marker)
    }
}

/// Adds an invisible signature field with an empty signature to `document`. Runs in the sandbox,
/// with the rest of the rendering, and must be the last change made.
///
/// Signatures the document arrived with are emptied: rewriting the file has already broken them,
/// and a reader would report that as a broken seal. The original keeps them.
pub fn add_slot(document: &mut Document, slot: &Slot) -> Result<(), lopdf::Error> {
    for object in document.objects.values_mut() {
        if let Object::Dictionary(field) = object
            && field
                .get(b"FT")
                .and_then(Object::as_name)
                .is_ok_and(|kind| kind == b"Sig")
        {
            field.remove(b"V");
        }
    }

    let mut contents: Vec<u8> = slot
        .marker
        .as_bytes()
        .chunks(2)
        .filter_map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect();
    contents.resize(CONTENTS_BYTES, 0);

    // `opening` expects these two side by side, in this order.
    let mut signature = Dictionary::new();
    signature.set(
        "ByteRange",
        vec![
            0.into(),
            LENGTH_PLACEHOLDER.into(),
            LENGTH_PLACEHOLDER.into(),
            LENGTH_PLACEHOLDER.into(),
        ],
    );
    signature.set("Contents", Object::String(contents, StringFormat::Hexadecimal));
    signature.set("Type", "Sig");
    signature.set("Filter", "Adobe.PPKLite");
    signature.set("SubFilter", "ETSI.CAdES.detached");
    signature.set("M", Object::string_literal(slot.at.as_str()));
    signature.set("Name", lopdf::text_string(&slot.signer));
    signature.set(
        "Reason",
        Object::string_literal("Seals this signed copy as made by Paperless"),
    );
    let signature = document.add_object(signature);

    let page = document
        .page_iter()
        .next()
        .ok_or_else(|| lopdf::Error::DictKey("Pages".to_string()))?;
    let field = document.add_object(dictionary! {
        "Type" => "Annot",
        "Subtype" => "Widget",
        "FT" => "Sig",
        "T" => Object::string_literal(format!("PaperlessSeal{}", &slot.marker[..8])),
        "V" => signature,
        "P" => page,
        "Rect" => vec![0.into(), 0.into(), 0.into(), 0.into()],
        // Printed and locked.
        "F" => 132,
    });
    let mut annotations = list(document, document.get_dictionary(page)?, b"Annots");
    annotations.push(field.into());
    document.get_dictionary_mut(page)?.set("Annots", annotations);

    let catalog = document.trailer.get(b"Root")?.as_reference()?;
    let mut form = dictionary_in(document, catalog, b"AcroForm");
    let mut fields = list(document, &form, b"Fields");
    fields.push(field.into());
    form.set("Fields", fields);
    // Signatures exist, and changing the file any way but by adding to it breaks them.
    form.set("SigFlags", 3);
    let catalog = document.get_dictionary_mut(catalog)?;
    catalog.set("AcroForm", form);
    // What an earlier certifying signature allowed.
    catalog.remove(b"Perms");

    Ok(())
}

/// The array at `key`, followed if it's a reference; empty when there's none.
fn list(document: &Document, dictionary: &Dictionary, key: &[u8]) -> Vec<Object> {
    dictionary
        .get(key)
        .and_then(|value| document.dereference(value))
        .and_then(|(_, value)| value.as_array().cloned())
        .unwrap_or_default()
}

fn dictionary_in(document: &Document, parent: ObjectId, key: &[u8]) -> Dictionary {
    document
        .get_dictionary(parent)
        .and_then(|parent| parent.get(key))
        .and_then(|value| document.dereference(value))
        .and_then(|(_, value)| value.as_dict().cloned())
        .unwrap_or_default()
}

/// `pdf` with its `slot` filled: everything but the signature itself is hashed and signed. Finds
/// the slot by its bytes, so the PDF isn't parsed beside the key.
pub async fn fill(mut pdf: Vec<u8>, slot: &Slot, provider: &dyn SealProvider) -> laravel::Result<Vec<u8>> {
    let missing = || laravel::Error::msg("The signed copy has no room for its seal.");
    let opening = slot.opening();
    let start = pdf
        .windows(opening.len())
        .position(|window| window == opening.as_bytes())
        .ok_or_else(missing)?;
    // The signature with its angle brackets, which is all the hash leaves out.
    let contents_start = start + opening.len() - slot.marker.len() - 1;
    let contents_end = contents_start + 2 * CONTENTS_BYTES + 2;
    if pdf.get(contents_end - 1) != Some(&b'>') {
        return Err(missing());
    }

    let range = format!(
        "/ByteRange[0 {contents_start} {contents_end} {}]",
        pdf.len() - contents_end
    );
    let range_end = contents_start - "/Contents".len();
    let room = range_end - start;
    if range.len() > room {
        return Err(missing());
    }
    pdf[start..range_end].copy_from_slice(format!("{range:<room$}").as_bytes());

    let digest = Sha256::new()
        .chain_update(&pdf[..contents_start])
        .chain_update(&pdf[contents_end..])
        .finalize();
    let signature = hex(&cms::detached(&digest, provider).await?);
    if signature.len() > 2 * CONTENTS_BYTES {
        return Err(laravel::Error::msg(
            "The seal's signature is larger than the room kept for it.",
        ));
    }
    let contents = format!("{signature:0<width$}", width = 2 * CONTENTS_BYTES);
    pdf[contents_start + 1..contents_end - 1].copy_from_slice(contents.as_bytes());

    Ok(pdf)
}
