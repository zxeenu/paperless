//! Removing what a PDF can do besides show its pages: scripts, actions that run on their own or
//! open other files and programs, and attached files. A PDF's readers include approvers and the
//! signed copy's recipients, whose software may run all of it. Links (`/URI` on a link) stay:
//! readers ask before following one, and they're common in contracts.
//!
//! Parses untrusted PDFs, so it runs in the sandbox (`sandbox:clean`, and `sandbox:sign` through
//! [`crate::signing::render`]), never on its own in the worker.

use std::collections::{BTreeSet, HashMap, HashSet};

use lopdf::{Dictionary, Object, ObjectId};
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
/// returning what it removed. A PDF with none is left exactly as it was.
pub fn strip(document: &mut lopdf::Document) -> BTreeSet<Removed> {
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

/// What active content `document` still has, if any.
pub fn find(document: &lopdf::Document) -> BTreeSet<Removed> {
    let mut copy = document.clone();
    strip(&mut copy)
}

/// What [`strip`] needs to know before changing anything: which objects are actions it removes,
/// file attachments, or catalogs whose opening action goes.
struct Found {
    removed_actions: HashMap<ObjectId, Removed>,
    attachments: HashSet<ObjectId>,
    removed_opening_actions: HashSet<ObjectId>,
}

impl Found {
    fn in_document(document: &lopdf::Document) -> Self {
        let mut found = Found {
            removed_actions: HashMap::new(),
            attachments: HashSet::new(),
            removed_opening_actions: HashSet::new(),
        };
        for (id, object) in &document.objects {
            let Some(dictionary) = dictionary_of(object) else {
                continue;
            };
            if let Some(kind) = action_kind(dictionary) {
                found.removed_actions.insert(*id, kind);
            }
            if is_attachment(dictionary) {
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
            Object::Dictionary(dictionary) => match action_kind(dictionary) {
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
            Object::Dictionary(dictionary) => is_attachment(dictionary),
            _ => false,
        }
    }
}

fn clean_object(object: &mut Object, id: Option<ObjectId>, found: &Found, removed: &mut BTreeSet<Removed>) {
    match object {
        Object::Dictionary(dictionary) => clean_dictionary(dictionary, id, found, removed),
        Object::Stream(stream) => {
            if stream.dict.get(b"Type").and_then(Object::as_name).ok() == Some(b"EmbeddedFile".as_slice()) {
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

    // Still referenced from somewhere other than `/A` or `/Next`: emptied, so nothing can run it.
    if let Some(kind) = action_kind(dictionary) {
        removed.insert(kind);
        *dictionary = Dictionary::new();
        return;
    }

    for (_, value) in dictionary.iter_mut() {
        clean_object(value, None, found, removed);
    }
}

/// The kind of active content `dictionary` is, if it's an action [`strip`] removes.
fn action_kind(dictionary: &Dictionary) -> Option<Removed> {
    let action = dictionary.get(b"S").and_then(Object::as_name).ok()?;
    if SCRIPT_ACTIONS.contains(&action) {
        Some(Removed::Scripts)
    } else if OUTSIDE_ACTIONS.contains(&action) {
        Some(Removed::OutsideActions)
    } else {
        None
    }
}

fn is_attachment(dictionary: &Dictionary) -> bool {
    dictionary.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"FileAttachment".as_slice())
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

/// `pdf` without its active content, or `None` when it has none, so it's left as it was. The
/// result is read back and checked again, so saving can't bring anything back.
pub fn clean(pdf: &[u8]) -> laravel::Result<Option<Cleaned>> {
    let pdf_error = |error: lopdf::Error| laravel::Error::msg(format!("{error}"));
    let mut document = lopdf::Document::load_mem(pdf).map_err(pdf_error)?;
    let removed = strip(&mut document);
    if removed.is_empty() {
        return Ok(None);
    }

    let mut cleaned = Vec::new();
    document.save_to(&mut cleaned)?;
    ensure_none(&lopdf::Document::load_mem(&cleaned).map_err(pdf_error)?)?;

    Ok(Some(Cleaned {
        pdf: cleaned,
        removed: removed.into_iter().collect(),
    }))
}

/// Refuses a document that still has active content.
pub fn ensure_none(document: &lopdf::Document) -> laravel::Result<()> {
    let left = find(document);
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

    fn mentions(document: &lopdf::Document, needle: &[u8]) -> bool {
        let mut bytes = Vec::new();
        document.clone().save_to(&mut bytes).unwrap();
        bytes.windows(needle.len()).any(|window| window == needle)
    }

    #[test]
    fn every_kind_of_active_content_is_removed_and_stays_removed_once_saved() {
        let dirty = pdf_with_active_content();
        assert_eq!(find(&load(&dirty)).len(), 4);

        let cleaned = clean(&dirty).unwrap().expect("there was something to remove");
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
        assert!(mentions(&saved, b"(Send)"));
    }

    #[test]
    fn a_pdf_without_active_content_is_left_as_it_was() {
        assert!(clean(&pdf()).unwrap().is_none());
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
