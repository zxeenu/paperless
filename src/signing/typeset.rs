//! The audit-trail pages typeset with Typst (`resources/signing/audit-trail.typ`), in any
//! language the trail is written in, Dhivehi right to left included, then merged after the
//! document's pages. Runs in the signing sandbox, as the rest of the signed copy does.
//!
//! The template is fixed and the trail reaches it only as JSON data, which Typst shows as text:
//! a name like `#read("/etc/passwd")` is printed, never run. The [`World`] serves the template,
//! that data and the bundled fonts, and nothing else: no files, no packages, no network.

use lopdf::{Object, ObjectId};
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

use super::audit_trail::{Entry, Trail};

const TEMPLATE: &str = include_str!("../../resources/signing/audit-trail.typ");

const FONTS: [&[u8]; 6] = [
    include_bytes!("../../resources/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../../resources/fonts/NotoSans-Bold.ttf"),
    include_bytes!("../../resources/fonts/NotoSansMono-Regular.ttf"),
    include_bytes!("../../resources/fonts/Faseyha_reg_hinted_v2.ttf"),
    include_bytes!("../../resources/fonts/Faseyha_bld_hinted_v2.ttf"),
    include_bytes!("../../resources/fonts/Faruma.ttf"),
];

/// The most characters any one piece of text keeps, so one long reason can't fill pages.
const MAX_TEXT: usize = 2000;
/// The most pages one trail may take.
const MAX_PAGES: usize = 200;

/// Adds `trail`'s pages after the document's last page; `page_count` is the document's own, for
/// its page-count field.
pub fn append(document: &mut lopdf::Document, trail: &Trail, page_count: usize) -> laravel::Result<()> {
    let pages = render(trail, page_count)?;
    merge(document, &pages)
}

/// The trail as a PDF of its own; `page_count` is the document's, for its page-count field.
pub fn render(trail: &Trail, page_count: usize) -> laravel::Result<Vec<u8>> {
    let data = serde_json::to_vec(&prepared(trail, page_count))?;
    let world = Sealed::new(data);

    let compiled = typst::compile::<PagedDocument>(&world).output.map_err(|errors| {
        let messages: Vec<String> = errors.iter().map(|error| error.message.to_string()).collect();
        laravel::Error::msg(format!("The audit trail couldn't be typeset: {}", messages.join("; ")))
    })?;
    if compiled.pages().len() > MAX_PAGES {
        return Err(laravel::Error::msg(format!(
            "The audit trail would take over {MAX_PAGES} pages."
        )));
    }

    let options = typst_pdf::PdfOptions {
        tagged: false,
        ..Default::default()
    };
    typst_pdf::pdf(&compiled, &options).map_err(|errors| {
        let messages: Vec<String> = errors.iter().map(|error| error.message.to_string()).collect();
        laravel::Error::msg(format!("The audit trail couldn't be written: {}", messages.join("; ")))
    })
}

/// `trail` as the template reads it: the page count filled in, and every text cut to length.
fn prepared(trail: &Trail, page_count: usize) -> Trail {
    let cut = |text: &str| -> String { text.chars().take(MAX_TEXT).collect() };

    Trail {
        title: cut(&trail.title),
        subtitle: cut(&trail.subtitle),
        footer: cut(&trail.footer),
        language: trail.language.clone(),
        rtl: trail.rtl,
        sections: trail
            .sections
            .iter()
            .map(|section| super::audit_trail::Section {
                heading: cut(&section.heading),
                entries: section
                    .entries
                    .iter()
                    .map(|entry| match entry {
                        Entry::Field { label, value, mono } => Entry::Field {
                            label: cut(label),
                            value: cut(value),
                            mono: *mono,
                        },
                        Entry::PageCount { label, value } => Entry::PageCount {
                            label: cut(label),
                            value: Some(
                                value
                                    .as_deref()
                                    .unwrap_or("{pages}, followed by this audit trail")
                                    .replace("{pages}", &page_count.to_string()),
                            ),
                        },
                        Entry::Subheading(text) => Entry::Subheading(cut(text)),
                        Entry::Note(text) => Entry::Note(cut(text)),
                        Entry::Event {
                            at,
                            local,
                            title,
                            details,
                        } => Entry::Event {
                            at: cut(at),
                            local: local.as_deref().map(cut),
                            title: cut(title),
                            details: details.iter().map(|detail| cut(detail)).collect(),
                        },
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// Everything Typst may see: the template, the trail's data, and the bundled fonts.
struct Sealed {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: FileId,
    data_id: FileId,
    template: Source,
    data: Bytes,
}

impl Sealed {
    fn new(data: Vec<u8>) -> Self {
        let file = |path: &str| {
            FileId::new(RootedPath::new(
                VirtualRoot::Project,
                VirtualPath::new(path).expect("a fixed path"),
            ))
        };
        let main = file("/audit-trail.typ");
        let fonts: Vec<Font> = FONTS.iter().flat_map(|bytes| Font::iter(Bytes::new(*bytes))).collect();

        Self {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
            main,
            data_id: file("/data.json"),
            template: Source::new(main, TEMPLATE.to_string()),
            data: Bytes::new(data),
        }
    }
}

impl World for Sealed {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            Ok(self.template.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.data_id {
            Ok(self.data.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

/// Copies `pdf`'s pages, with everything they use, after `document`'s last page.
pub fn merge(document: &mut lopdf::Document, pdf: &[u8]) -> laravel::Result<()> {
    let pdf_error = |error: lopdf::Error| laravel::Error::msg(format!("{error}"));
    let mut other = lopdf::Document::load_mem(pdf).map_err(pdf_error)?;
    split_thaana_clusters(&mut other);
    other.renumber_objects_with(document.max_id + 1);

    let pages: Vec<ObjectId> = other.get_pages().into_values().collect();
    // Attributes a page may inherit from its page tree, which isn't copied.
    for &page in &pages {
        for key in [b"MediaBox".as_slice(), b"CropBox", b"Resources", b"Rotate"] {
            if let Some(value) = inherited(&other, page, key) {
                other
                    .get_object_mut(page)
                    .and_then(Object::as_dict_mut)
                    .map_err(pdf_error)?
                    .set(key, value);
            }
        }
    }

    let root = document
        .catalog()
        .and_then(|catalog| catalog.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(pdf_error)?;

    let skipped: Vec<ObjectId> = other
        .objects
        .iter()
        .filter(|(_, object)| {
            object
                .as_dict()
                .and_then(|dict| dict.get_type())
                .is_ok_and(|kind| kind == b"Catalog" || kind == b"Pages")
        })
        .map(|(&id, _)| id)
        .chain(other.trailer.get(b"Info").and_then(Object::as_reference).ok())
        .collect();
    for (id, mut object) in other.objects {
        if skipped.contains(&id) {
            continue;
        }
        if pages.contains(&id)
            && let Ok(page) = object.as_dict_mut()
        {
            page.set("Parent", root);
        }
        document.objects.insert(id, object);
    }
    document.max_id = document.max_id.max(other.max_id);

    let root = document
        .get_object_mut(root)
        .and_then(Object::as_dict_mut)
        .map_err(pdf_error)?;
    let mut kids = root
        .get(b"Kids")
        .and_then(Object::as_array)
        .cloned()
        .unwrap_or_default();
    kids.extend(pages.iter().map(|&id| Object::Reference(id)));
    let total = root.get(b"Count").and_then(Object::as_i64).unwrap_or(0) + pages.len() as i64;
    root.set("Kids", kids);
    root.set("Count", total);

    Ok(())
}

fn is_letter(c: char) -> bool {
    ('\u{0780}'..='\u{07A5}').contains(&c)
}

fn is_fili(c: char) -> bool {
    ('\u{07A6}'..='\u{07B0}').contains(&c)
}

/// Typst draws a Thaana letter and its vowel mark (fili) as separate glyphs but gives each the
/// text of both, in its text map or in an `ActualText` span, so copying or searching the trail
/// finds each letter twice. Gives the letter's glyph the letter and the mark's glyph, which is
/// the narrow one, the mark, and drops those spans, as the drawn trail does: a Thaana glyph is
/// always the same letter or mark.
fn split_thaana_clusters(document: &mut lopdf::Document) {
    let (letter, fili) = (is_letter, is_fili);
    drop_thaana_actual_text(document);

    let fonts: Vec<(ObjectId, std::collections::HashMap<u16, f32>)> = document
        .objects
        .values()
        .filter_map(|object| {
            let font = object.as_dict().ok()?;
            if font.get(b"Subtype").and_then(Object::as_name).ok()? != b"Type0" {
                return None;
            }
            let to_unicode = font.get(b"ToUnicode").and_then(Object::as_reference).ok()?;
            let descendant = match font.get(b"DescendantFonts").ok()? {
                Object::Array(fonts) => fonts.first()?.clone(),
                other => other.clone(),
            };
            let descendant = match descendant {
                Object::Reference(id) => document.get_dictionary(id).ok()?,
                Object::Dictionary(ref dict) => dict,
                _ => return None,
            };
            Some((
                to_unicode,
                widths(descendant.get(b"W").and_then(Object::as_array).ok()?),
            ))
        })
        .collect();

    for (to_unicode, widths) in fonts {
        let Ok(stream) = document.get_object_mut(to_unicode).and_then(Object::as_stream_mut) else {
            continue;
        };
        let Ok(content) = stream
            .decompressed_content()
            .or_else(|_| Ok::<_, ()>(stream.content.clone()))
        else {
            continue;
        };
        let cmap = String::from_utf8_lossy(&content);
        let mut changed = false;
        let lines: Vec<String> = cmap
            .lines()
            .map(|line| {
                let Some((code, text)) = line.strip_prefix('<').and_then(|rest| rest.split_once("> <")) else {
                    return line.to_string();
                };
                let units: Vec<u16> = text
                    .trim_end_matches('>')
                    .as_bytes()
                    .chunks(4)
                    .filter_map(|unit| u16::from_str_radix(std::str::from_utf8(unit).ok()?, 16).ok())
                    .collect();
                let chars: Vec<char> = String::from_utf16_lossy(&units).chars().collect();
                let (Ok(glyph), [first, second]) = (u16::from_str_radix(code, 16), chars.as_slice()) else {
                    return line.to_string();
                };
                if !letter(*first) || !fili(*second) {
                    return line.to_string();
                }

                changed = true;
                let kept = if widths.get(&glyph).is_some_and(|width| *width < 200.0) {
                    *second
                } else {
                    *first
                };
                format!("<{code}> <{:04X}>", kept as u32)
            })
            .collect();

        if changed {
            stream.dict.remove(b"Filter");
            stream.dict.remove(b"DecodeParms");
            stream.set_content(lines.join("\n").into_bytes());
        }
    }
}

/// Removes `ActualText` spans that hold just one Thaana letter with its mark, keeping what's
/// inside them.
fn drop_thaana_actual_text(document: &mut lopdf::Document) {
    let cluster = |operands: &[Object]| {
        let Some(Ok(properties)) = operands.get(1).map(Object::as_dict) else {
            return false;
        };
        let Ok(Object::String(bytes, _)) = properties.get(b"ActualText") else {
            return false;
        };
        let units: Vec<u16> = bytes
            .strip_prefix(&[0xFE, 0xFF])
            .unwrap_or(bytes)
            .chunks(2)
            .map(|pair| u16::from_be_bytes([pair[0], *pair.get(1).unwrap_or(&0)]))
            .collect();
        let chars: Vec<char> = String::from_utf16_lossy(&units).chars().collect();
        matches!(chars.as_slice(), [first, second] if is_letter(*first) && is_fili(*second))
    };

    let streams: Vec<ObjectId> = document
        .get_pages()
        .into_values()
        .flat_map(|page| document.get_page_contents(page))
        .collect();
    for id in streams {
        let Ok(stream) = document.get_object_mut(id).and_then(Object::as_stream_mut) else {
            continue;
        };
        let Ok(content) = stream
            .decompressed_content()
            .or_else(|_| Ok::<_, ()>(stream.content.clone()))
        else {
            continue;
        };
        let Ok(decoded) = lopdf::content::Content::decode(&content) else {
            continue;
        };

        // Whether each open marked-content section is one being dropped.
        let mut open: Vec<bool> = Vec::new();
        let mut changed = false;
        let operations: Vec<lopdf::content::Operation> = decoded
            .operations
            .into_iter()
            .filter(|operation| match operation.operator.as_str() {
                "BDC" => {
                    let drop = cluster(&operation.operands);
                    open.push(drop);
                    changed |= drop;
                    !drop
                }
                "BMC" => {
                    open.push(false);
                    true
                }
                "EMC" => !open.pop().unwrap_or(false),
                _ => true,
            })
            .collect();

        if changed && let Ok(encoded) = (lopdf::content::Content { operations }).encode() {
            stream.dict.remove(b"Filter");
            stream.dict.remove(b"DecodeParms");
            stream.set_content(encoded);
        }
    }
}

/// A CID font's `W` array as each glyph's width, in thousandths of the font size.
fn widths(array: &[Object]) -> std::collections::HashMap<u16, f32> {
    let number = |object: &Object| {
        object
            .as_float()
            .ok()
            .or_else(|| object.as_i64().ok().map(|n| n as f32))
    };
    let mut widths = std::collections::HashMap::new();
    let mut index = 0;
    while index + 1 < array.len() {
        let Some(first) = number(&array[index]) else {
            break;
        };
        match &array[index + 1] {
            Object::Array(each) => {
                for (offset, width) in each.iter().enumerate() {
                    if let Some(width) = number(width) {
                        widths.insert(first as u16 + offset as u16, width);
                    }
                }
                index += 2;
            }
            last => {
                let (Some(last), Some(width)) = (number(last), array.get(index + 2).and_then(number)) else {
                    break;
                };
                for glyph in first as u16..=last as u16 {
                    widths.insert(glyph, width);
                }
                index += 3;
            }
        }
    }

    widths
}

/// `key` on the page, or on the nearest of its page-tree ancestors that has it.
fn inherited(document: &lopdf::Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut node = document.get_dictionary(page).ok()?;
    if node.has(key) {
        return None;
    }

    // A tree deeper than this is broken.
    for _ in 0..32 {
        let parent = node.get(b"Parent").and_then(Object::as_reference).ok()?;
        node = document.get_dictionary(parent).ok()?;
        if let Ok(value) = node.get(key) {
            return Some(value.clone());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signing::audit_trail::Section;

    fn sample(language: &str, rtl: bool, name: &str) -> Trail {
        Trail {
            title: if rtl {
                "އޮޑިޓް ޓްރެއިލް"
            } else {
                "Audit trail"
            }
            .into(),
            subtitle: "How it was approved.".into(),
            sections: vec![Section {
                heading: "Signatories".into(),
                entries: vec![
                    Entry::Field {
                        label: "Signatory".into(),
                        value: format!("{name} <ali@example.com>"),
                        mono: false,
                    },
                    Entry::PageCount {
                        label: "Pages".into(),
                        value: None,
                    },
                    Entry::Field {
                        label: "SHA-256".into(),
                        value: "3f7a9c0d".into(),
                        mono: true,
                    },
                    Entry::Subheading("Level 1".into()),
                    Entry::Note("A note.".into()),
                    Entry::Event {
                        at: "2026-12-12 10:30:00 UTC".into(),
                        local: Some("2026-12-12 15:30:00 +05:00".into()),
                        title: format!("{name} approved and signed"),
                        details: vec!["Reason: ]$ #{1+1} {0}".into()],
                    },
                ],
            }],
            footer: "Paperless audit trail".into(),
            language: language.into(),
            rtl,
        }
    }

    fn text(pdf: &[u8]) -> String {
        let document = lopdf::Document::load_mem(pdf).expect("a PDF");
        let pages: Vec<u32> = document.get_pages().keys().copied().collect();
        document.extract_text(&pages).expect("its text")
    }

    #[test]
    fn writes_what_it_is_given_as_text_and_never_runs_it() {
        let pdf = render(&sample("en", false, r#"#read("/etc/passwd")"#), 3).expect("typeset");
        let text = text(&pdf);

        assert!(text.contains(r#"#read("/etc/passwd")"#), "{text}");
        assert!(text.contains("#{1+1}"), "{text}");
        assert!(text.contains("3, followed by this audit trail"), "{text}");
        assert!(!text.contains("root:"), "{text}");
    }

    #[test]
    fn typesets_dhivehi_right_to_left() {
        let mut document =
            lopdf::Document::load_mem(&render(&sample("en", false, "Ali"), 1).expect("typeset")).expect("a PDF");
        merge(
            &mut document,
            &render(&sample("dv", true, "ޢަލީ މުޙައްމަދު"), 1).expect("typeset"),
        )
        .expect("merged");
        let mut pdf = Vec::new();
        document.save_to(&mut pdf).expect("saved");
        if let Ok(path) = std::env::var("TYPESET_SAMPLE") {
            std::fs::write(path, &pdf).expect("written");
        }
        assert!(text(&pdf).contains("ali@example.com"));
    }

    #[test]
    fn merged_pages_follow_the_document_and_carry_what_they_use() {
        let mut document =
            lopdf::Document::load_mem(&render(&sample("en", false, "Ali"), 1).expect("typeset")).expect("a PDF");
        let before = document.get_pages().len();

        merge(&mut document, &render(&sample("dv", true, "ޢަލީ"), 1).expect("typeset")).expect("merged");

        let pages = document.get_pages();
        assert_eq!(pages.len(), before * 2);
        for &page in pages.values() {
            let dictionary = document.get_dictionary(page).expect("a page");
            assert!(dictionary.has(b"MediaBox") || inherited(&document, page, b"MediaBox").is_some());
            assert!(!document.get_page_fonts(page).unwrap_or_default().is_empty());
        }
        crate::active_content::ensure_none(&document).expect("no active content");
        let mut saved = Vec::new();
        document.save_to(&mut saved).expect("saved");
        assert!(text(&saved).contains("Ali"));
    }
}
