//! Removing what a PDF can do besides show its pages: scripts, actions that run on their own or
//! open other files and programs, and attached files. A PDF's readers include approvers and the
//! signed copy's recipients, whose software may run all of it. Links (`/URI` on a link) stay:
//! readers ask before following one, and they're common in contracts.
//!
//! Parses untrusted PDFs, so it runs in the sandbox (`sandbox:document`, and `sandbox:sign` through
//! [`crate::signing::render`]), never on its own in the worker.

use std::collections::{BTreeSet, HashMap, HashSet};

use lopdf::xref::XrefEntry;
use lopdf::{Dictionary, Object, ObjectId, StringFormat};
use serde::{Deserialize, Serialize};

/// A kind of active content, as people are told it was removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Removed {
    /// JavaScript anywhere, and XFA forms, which carry their own.
    Scripts,
    /// Actions run without a click: on opening the document or a page, or on a form field.
    AutomaticActions,
    /// Actions that start a program, open another file, play media or send form data.
    OutsideActions,
    /// Files attached to the document.
    AttachedFiles,
}

impl Removed {
    /// The key of what was removed, as a list item.
    pub fn describe(self) -> &'static str {
        match self {
            Removed::Scripts => "documents.removedContent.scripts",
            Removed::AutomaticActions => "documents.removedContent.automaticActions",
            Removed::OutsideActions => "documents.removedContent.outsideActions",
            Removed::AttachedFiles => "documents.removedContent.attachedFiles",
        }
    }
}

/// Action types that run a script or reach outside the document.
const SCRIPT_ACTIONS: [&[u8]; 1] = [b"JavaScript"];
const OUTSIDE_ACTIONS: [&[u8]; 9] = [
    b"Launch",
    b"SubmitForm",
    b"ImportData",
    b"GoToR",
    b"GoToE",
    b"Rendition",
    b"Movie",
    b"Sound",
    b"RichMediaExecute",
];

/// What an opening action may do and stay: show a place in the document.
const HARMLESS_OPENING_ACTIONS: [&[u8]; 1] = [b"GoTo"];

/// Removes every kind of active content from `document` and drops the objects left unreferenced,
/// returning what it removed.
pub fn strip(document: &mut lopdf::Document) -> BTreeSet<Removed> {
    settle(document);
    let found = Found::in_document(document);
    let mut removed = BTreeSet::new();

    let mut trailer = std::mem::take(&mut document.trailer);
    clean_dictionary(&mut trailer, None, &found, &mut removed);
    document.trailer = trailer;
    for (id, object) in document.objects.iter_mut() {
        clean_object(object, Some(*id), &found, &mut removed);
    }

    if !removed.is_empty() {
        document.prune_objects();
    }
    removed
}

/// Whether something in `document` refers to an object its cross-reference table lists as in use
/// but that couldn't be read. Writing the PDF anew would lose that object, such as a page, where a
/// reader might have repaired it.
pub fn has_unreadable_objects(document: &lopdf::Document) -> bool {
    references(document).into_iter().any(|id| {
        !document.objects.contains_key(&id)
            && matches!(
                document.reference_table.get(id.0),
                Some(XrefEntry::Normal { .. } | XrefEntry::Compressed { .. })
            )
    })
}

/// Every object id `document` refers to, from its trailer and its objects. A cross-reference
/// stream's own references are left out: they describe the file as it was read, such as the
/// `/Encrypt` dictionary decrypting drops, and are never written again.
fn references(document: &lopdf::Document) -> BTreeSet<ObjectId> {
    let mut found = BTreeSet::new();
    let mut waiting: Vec<&Object> = document.trailer.iter().map(|(_, value)| value).collect();
    waiting.extend(document.objects.values().filter(
        |object| !matches!(object, Object::Stream(stream) if stream.dict.get_type().is_ok_and(|kind| kind == b"XRef")),
    ));
    while let Some(object) = waiting.pop() {
        match object {
            Object::Reference(id) => {
                found.insert(*id);
            }
            Object::Array(items) => waiting.extend(items),
            Object::Dictionary(dictionary) => waiting.extend(dictionary.iter().map(|(_, value)| value)),
            Object::Stream(stream) => waiting.extend(stream.dict.iter().map(|(_, value)| value)),
            _ => {}
        }
    }
    found
}

/// Leaves nothing in `document` that another reader could take differently once it's saved: a
/// reference to an object that isn't there becomes `null`, as readers take it, so none of them
/// goes looking for the object in the file's raw text; and every string is written in hex, so
/// none carries raw text such a search could find.
fn settle(document: &mut lopdf::Document) {
    let present: BTreeSet<ObjectId> = document.objects.keys().copied().collect();
    let mut trailer = Object::Dictionary(std::mem::take(&mut document.trailer));
    let mut waiting: Vec<&mut Object> = vec![&mut trailer];
    waiting.extend(document.objects.values_mut());
    while let Some(object) = waiting.pop() {
        match object {
            Object::Reference(id) if !present.contains(id) => *object = Object::Null,
            Object::String(_, format) => *format = StringFormat::Hexadecimal,
            Object::Array(items) => waiting.extend(items.iter_mut()),
            Object::Dictionary(dictionary) => waiting.extend(dictionary.iter_mut().map(|(_, value)| value)),
            Object::Stream(stream) => waiting.extend(stream.dict.iter_mut().map(|(_, value)| value)),
            _ => {}
        }
    }
    if let Object::Dictionary(trailer) = trailer {
        document.trailer = trailer;
    }
}

/// What active content `document` still has, if any.
pub fn find(document: &lopdf::Document) -> BTreeSet<Removed> {
    let mut copy = document.clone();
    strip(&mut copy)
}

/// What [`strip`] needs to know before changing anything: which objects are actions it removes,
/// file attachments, or catalogs whose opening action goes.
struct Found {
    /// Every object that's only a name, by way of other references too: an action's type may be one.
    names: HashMap<ObjectId, Vec<u8>>,
    removed_actions: HashMap<ObjectId, Removed>,
    attachments: HashSet<ObjectId>,
    removed_opening_actions: HashSet<ObjectId>,
}

impl Found {
    fn in_document(document: &lopdf::Document) -> Self {
        let names = document
            .objects
            .iter()
            .filter(|(_, object)| matches!(object, Object::Name(_) | Object::Reference(_)))
            .filter_map(|(id, object)| {
                let (_, resolved) = document.dereference(object).ok()?;
                Some((*id, resolved.as_name().ok()?.to_vec()))
            })
            .collect();
        let mut found = Found {
            names,
            removed_actions: HashMap::new(),
            attachments: HashSet::new(),
            removed_opening_actions: HashSet::new(),
        };
        for (id, object) in &document.objects {
            let Some(dictionary) = dictionary_of(object) else {
                continue;
            };
            if let Some(kind) = found.action_kind(dictionary)
                && !is_structure(dictionary)
            {
                found.removed_actions.insert(*id, kind);
            }
            if found.is_attachment_annotation(dictionary) {
                found.attachments.insert(*id);
            }
            if let Ok(opening) = dictionary.get(b"OpenAction")
                && !is_harmless_opening(document, opening)
            {
                found.removed_opening_actions.insert(*id);
            }
        }
        found
    }

    /// The name `dictionary` has under `key`, written there or in an object it refers to.
    fn name<'a>(&'a self, dictionary: &'a Dictionary, key: &[u8]) -> Option<&'a [u8]> {
        match dictionary.get(key).ok()? {
            Object::Name(name) => Some(name),
            Object::Reference(id) => self.names.get(id).map(Vec::as_slice),
            _ => None,
        }
    }

    /// The kind of active content `dictionary` is, if it's an action [`strip`] removes.
    fn action_kind(&self, dictionary: &Dictionary) -> Option<Removed> {
        let action = self.name(dictionary, b"S")?;
        if SCRIPT_ACTIONS.contains(&action) {
            Some(Removed::Scripts)
        } else if OUTSIDE_ACTIONS.contains(&action) {
            Some(Removed::OutsideActions)
        } else {
            None
        }
    }

    fn is_attachment_annotation(&self, dictionary: &Dictionary) -> bool {
        self.name(dictionary, b"Subtype") == Some(b"FileAttachment".as_slice())
    }

    /// Whether `object`, or what it refers to, is an action [`strip`] removes, and which kind.
    fn removed_action(&self, object: &Object, removed: &mut BTreeSet<Removed>) -> bool {
        match object {
            Object::Reference(id) => match self.removed_actions.get(id) {
                Some(kind) => {
                    removed.insert(*kind);
                    true
                }
                None => false,
            },
            Object::Dictionary(dictionary) => match self.action_kind(dictionary) {
                Some(kind) => {
                    removed.insert(kind);
                    true
                }
                None => false,
            },
            _ => false,
        }
    }

    fn is_attachment(&self, object: &Object) -> bool {
        match object {
            Object::Reference(id) => self.attachments.contains(id),
            Object::Dictionary(dictionary) => self.is_attachment_annotation(dictionary),
            _ => false,
        }
    }
}

fn clean_object(object: &mut Object, id: Option<ObjectId>, found: &Found, removed: &mut BTreeSet<Removed>) {
    match object {
        Object::Dictionary(dictionary) => clean_dictionary(dictionary, id, found, removed),
        Object::Stream(stream) => {
            if found.name(&stream.dict, b"Type") == Some(b"EmbeddedFile".as_slice()) {
                removed.insert(Removed::AttachedFiles);
            }
            clean_dictionary(&mut stream.dict, id, found, removed);
        }
        Object::Array(array) => clean_array(array, found, removed),
        _ => {}
    }
}

fn clean_array(array: &mut Vec<Object>, found: &Found, removed: &mut BTreeSet<Removed>) {
    array.retain(|element| {
        if found.is_attachment(element) {
            removed.insert(Removed::AttachedFiles);
            return false;
        }
        !found.removed_action(element, removed)
    });
    for element in array.iter_mut() {
        clean_object(element, None, found, removed);
    }
}

fn clean_dictionary(dictionary: &mut Dictionary, id: Option<ObjectId>, found: &Found, removed: &mut BTreeSet<Removed>) {
    let mut take = |key: &[u8], kind: Removed| {
        if dictionary.remove(key).is_some() {
            removed.insert(kind);
        }
    };
    take(b"AA", Removed::AutomaticActions);
    take(b"JS", Removed::Scripts);
    take(b"JavaScript", Removed::Scripts);
    take(b"XFA", Removed::Scripts);
    take(b"EmbeddedFiles", Removed::AttachedFiles);
    take(b"EF", Removed::AttachedFiles);
    if id.is_some_and(|id| found.removed_opening_actions.contains(&id)) {
        take(b"OpenAction", Removed::AutomaticActions);
    }

    for key in [b"A".as_slice(), b"Next".as_slice()] {
        let Ok(value) = dictionary.get(key) else {
            continue;
        };
        if found.removed_action(value, removed) {
            dictionary.remove(key);
        }
    }

    // The document's structure only looks like an action: it keeps everything but the action type.
    if is_structure(dictionary)
        && let Some(kind) = found.action_kind(dictionary)
    {
        removed.insert(kind);
        dictionary.remove(b"S");
    }
    // Still referenced from somewhere other than `/A` or `/Next`: emptied, so nothing can run it.
    if let Some(kind) = found.action_kind(dictionary) {
        removed.insert(kind);
        *dictionary = Dictionary::new();
        return;
    }
    if found.is_attachment_annotation(dictionary) {
        removed.insert(Removed::AttachedFiles);
        *dictionary = Dictionary::new();
        return;
    }

    for (_, value) in dictionary.iter_mut() {
        clean_object(value, None, found, removed);
    }
}

/// The catalog and the page tree, which are never emptied: the document needs them.
fn is_structure(dictionary: &Dictionary) -> bool {
    matches!(
        dictionary.get(b"Type").and_then(Object::as_name),
        Ok(b"Catalog" | b"Pages" | b"Page")
    )
}

/// Whether cleaning `document` keeps every page it has, each still a page once the copy is read
/// back. A page `lopdf` couldn't read, or one cleaning would break, would be missing from the copy.
pub fn cleaning_keeps_pages(document: &lopdf::Document) -> bool {
    let pages = document.get_pages().len();
    let mut copy = document.clone();
    strip(&mut copy);
    let mut saved = Vec::new();
    if copy.save_to(&mut saved).is_err() {
        return false;
    }
    let Ok(saved) = lopdf::Document::load_mem(&saved) else {
        return false;
    };

    let kept = saved.get_pages();
    kept.len() == pages
        && kept
            .values()
            .all(|id| matches!(saved.get_dictionary(*id).and_then(Dictionary::get_type), Ok(b"Page")))
}

/// An opening action that only shows a place in the document: a destination, or a `GoTo`.
fn is_harmless_opening(document: &lopdf::Document, opening: &Object) -> bool {
    match document.dereference(opening) {
        Ok((_, Object::Array(_))) => true,
        Ok((_, Object::Dictionary(action))) => {
            !action.has(b"Next")
                && action
                    .get(b"S")
                    .and_then(Object::as_name)
                    .is_ok_and(|kind| HARMLESS_OPENING_ACTIONS.contains(&kind))
        }
        _ => false,
    }
}

fn dictionary_of(object: &Object) -> Option<&Dictionary> {
    match object {
        Object::Dictionary(dictionary) => Some(dictionary),
        Object::Stream(stream) => Some(&stream.dict),
        _ => None,
    }
}

/// What cleaning an upload made of it: the PDF without its active content, and what was removed.
#[derive(Debug)]
pub struct Cleaned {
    pub pdf: Vec<u8>,
    pub removed: Vec<Removed>,
}

/// `pdf` written anew without its active content. Even a PDF with none is rewritten: objects
/// `lopdf` can't read are skipped here, but another reader may repair them and run what they hold,
/// so only what was read and checked is kept. The result is read back and checked again, so saving
/// can't bring anything back.
pub fn clean(pdf: &[u8]) -> laravel::Result<Cleaned> {
    let mut document = lopdf::Document::load_mem(pdf)?;
    let removed = strip(&mut document);

    let mut cleaned = Vec::new();
    document.save_to(&mut cleaned)?;
    // Freed before the copy is read: a large PDF has to fit in the sandbox's memory.
    drop(document);
    // Stripped in place rather than through `find`, which would copy it.
    refuse_left(strip(&mut lopdf::Document::load_mem(&cleaned)?))?;

    Ok(Cleaned {
        pdf: cleaned,
        removed: removed.into_iter().collect(),
    })
}

/// Refuses a document that still has active content.
pub fn ensure_none(document: &lopdf::Document) -> laravel::Result<()> {
    refuse_left(find(document))
}

/// Refuses a document in which `left` was still found.
fn refuse_left(left: BTreeSet<Removed>) -> laravel::Result<()> {
    if left.is_empty() {
        return Ok(());
    }

    Err(laravel::Error::msg(format!(
        "The PDF still has active content after cleaning: {}.",
        left.iter()
            .map(|kind| crate::i18n::translate(crate::i18n::ENGLISH, kind.describe(), &[]))
            .collect::<Vec<_>>()
            .join(", ")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{pdf, pdf_with_active_content};
    use lopdf::dictionary;

    fn load(bytes: &[u8]) -> lopdf::Document {
        lopdf::Document::load_mem(bytes).unwrap()
    }

    /// Whether `needle` is in any of the document's names or strings, or its raw bytes.
    fn mentions(document: &lopdf::Document, needle: &[u8]) -> bool {
        let has = |bytes: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
        let mut bytes = Vec::new();
        document.clone().save_to(&mut bytes).unwrap();
        let mut waiting: Vec<&Object> = document.objects.values().collect();
        waiting.extend(document.trailer.iter().map(|(_, value)| value));
        while let Some(object) = waiting.pop() {
            match object {
                Object::String(text, _) | Object::Name(text) if has(text) => return true,
                Object::Array(items) => waiting.extend(items),
                Object::Dictionary(dictionary) => waiting.extend(dictionary.iter().map(|(_, value)| value)),
                Object::Stream(stream) => waiting.extend(stream.dict.iter().map(|(_, value)| value)),
                _ => {}
            }
        }
        has(&bytes)
    }

    #[test]
    fn every_kind_of_active_content_is_removed_and_stays_removed_once_saved() {
        let dirty = pdf_with_active_content();
        assert_eq!(find(&load(&dirty)).len(), 4);

        let cleaned = clean(&dirty).unwrap();
        assert_eq!(
            cleaned.removed,
            vec![
                Removed::Scripts,
                Removed::AutomaticActions,
                Removed::OutsideActions,
                Removed::AttachedFiles
            ]
        );

        let saved = load(&cleaned.pdf);
        assert!(find(&saved).is_empty());
        assert_eq!(saved.get_pages().len(), 1);
        for gone in [
            b"app.alert".as_slice(),
            b"calc.exe",
            b"evil.example",
            b"payload.exe",
            b"<xdp/>",
            b"FileAttachment",
        ] {
            assert!(!mentions(&saved, gone), "{} is gone", String::from_utf8_lossy(gone));
        }
        // Links stay, and so does the form field, without its action.
        assert!(mentions(&saved, b"https://example.com/terms"));
        assert!(mentions(&saved, b"Send"));
    }

    #[test]
    fn a_pdf_without_active_content_keeps_its_pages() {
        let cleaned = clean(&pdf()).unwrap();

        assert!(cleaned.removed.is_empty());
        assert_eq!(load(&cleaned.pdf).get_pages().len(), load(&pdf()).get_pages().len());
    }

    /// A one-page PDF with a link whose action is the object `action`, and the object `name`.
    fn pdf_with_link(action: &str, name: &str) -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /Link /Rect [0 0 300 300] /A 5 0 R >>",
            action,
            name,
        ];
        let mut pdf = "%PDF-1.7\n".to_string();
        let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
        for (index, object) in objects.iter().enumerate() {
            table.push_str(&format!("{:010} 00000 n \n", pdf.len()));
            pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
        }
        let start = pdf.len();
        pdf.push_str(&format!(
            "{table}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n",
            objects.len() + 1
        ));
        pdf.into_bytes()
    }

    #[test]
    fn an_action_whose_type_is_in_another_object_is_removed() {
        let cleaned = clean(&pdf_with_link("<< /S 6 0 R /F (calc.exe) >>", "/Launch")).unwrap();

        assert_eq!(cleaned.removed, vec![Removed::OutsideActions]);
        assert!(!mentions(&load(&cleaned.pdf), b"calc.exe"));
    }

    #[test]
    fn a_pdf_needing_an_object_that_cant_be_read_is_refused() {
        for broken in [
            "<< /S /Launch /F (calc.exe) /X --5 >>",
            "<< /S /Launch /F (calc.exe) /X ) >>",
            "<< /S /Launch /F (calc.exe) ",
        ] {
            let pdf = pdf_with_link(broken, "null");

            assert_eq!(
                crate::models::Document::pdf_refusal(&pdf),
                Some("is damaged and can't be opened"),
                "{broken}"
            );
        }
        assert_eq!(
            crate::models::Document::pdf_refusal(&pdf_with_link("<< /S /URI >>", "null")),
            None
        );
    }

    #[test]
    fn a_page_that_looks_like_an_action_keeps_its_place() {
        let mut document = load(&pdf());
        let page = *document.get_pages().get(&1).unwrap();
        document.get_dictionary_mut(page).unwrap().set("S", "Launch");
        let mut bytes = Vec::new();
        document.save_to(&mut bytes).unwrap();

        assert_eq!(crate::models::Document::pdf_refusal(&bytes), None);
        let cleaned = load(&clean(&bytes).unwrap().pdf);
        assert_eq!(cleaned.get_pages().len(), 1);
        assert!(find(&cleaned).is_empty());
    }

    #[test]
    fn strings_keep_no_raw_text_and_missing_objects_become_null() {
        // A string holding what looks like an object, and a link to an object that isn't there.
        let pdf = pdf_with_link(
            "<< /S /URI /URI (https://example.com) /T (3 0 obj << /S /JavaScript /JS (app.alert\\(1\\)) >> endobj) /X 99 0 R >>",
            "null",
        );
        let cleaned = clean(&pdf).unwrap();

        assert!(!cleaned.pdf.windows(9).any(|window| window == b"app.alert"));
        assert!(!cleaned.pdf.windows(6).any(|window| window == b"99 0 R"));
        let saved = load(&cleaned.pdf);
        let link = saved
            .objects
            .values()
            .filter_map(|object| object.as_dict().ok())
            .find(|dictionary| dictionary.has(b"URI"))
            .expect("the link stays");
        assert_eq!(link.get(b"URI").unwrap().as_str().unwrap(), b"https://example.com");
        assert!(matches!(link.get(b"X"), Ok(Object::Null) | Err(_)));
    }

    #[test]
    fn an_opening_action_that_only_shows_a_page_stays() {
        let mut document = load(&pdf());
        let page = *document.get_pages().get(&1).unwrap();
        let catalog = document.trailer.get(b"Root").unwrap().as_reference().unwrap();
        let destination = Object::Array(vec![page.into(), "Fit".into()]);
        document
            .get_dictionary_mut(catalog)
            .unwrap()
            .set("OpenAction", destination);

        assert!(strip(&mut document).is_empty());
        assert!(document.catalog().unwrap().has(b"OpenAction"));
    }

    #[test]
    fn a_script_referenced_from_anywhere_else_is_emptied() {
        let mut document = load(&pdf());
        let script = document.add_object(dictionary! {
            "S" => "JavaScript",
            "JS" => Object::string_literal("app.alert(1)"),
        });
        let catalog = document.trailer.get(b"Root").unwrap().as_reference().unwrap();
        document.get_dictionary_mut(catalog).unwrap().set("Unusual", script);

        assert_eq!(strip(&mut document), BTreeSet::from([Removed::Scripts]));
        assert!(find(&document).is_empty());
        assert!(!mentions(&document, b"app.alert"));
    }
}
