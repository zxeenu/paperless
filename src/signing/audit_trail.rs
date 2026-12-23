//! Pages added to the end of a signed copy, recording everything that happened on the way to its
//! approval. Real text in embedded Noto fonts (see [`super::fonts`]), so any viewer shows it, in
//! any script the fonts cover, and it can be searched.

use lopdf::{Dictionary, Object, ObjectId, Stream, dictionary};
use serde::{Deserialize, Serialize};

use super::fonts::{self, Fonts, Style as Font};

const PAGE_WIDTH: f64 = 595.0;
const PAGE_HEIGHT: f64 = 842.0;
const MARGIN: f64 = 50.0;
const FOOTER_SPACE: f64 = 30.0;
/// Where values start, after their labels.
const VALUE_X: f64 = MARGIN + 130.0;

#[derive(Serialize, Deserialize)]
pub struct Trail {
    pub title: String,
    pub subtitle: String,
    pub sections: Vec<Section>,
    /// Shown at the foot of every trail page, before its page number.
    pub footer: String,
    /// The language it's written in, such as `en` or `dv`. Only the Typst trail uses it (and
    /// `rtl`); these pages are always in English.
    #[serde(default = "english")]
    pub language: String,
    /// Written right to left, as Dhivehi is.
    #[serde(default)]
    pub rtl: bool,
}

fn english() -> String {
    "en".to_string()
}

#[derive(Serialize, Deserialize)]
pub struct Section {
    pub heading: String,
    pub entries: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
pub enum Entry {
    /// A label and its value side by side; `mono` for ids and hashes.
    Field { label: String, value: String, mono: bool },
    /// A field giving the document's own page count, which the trail follows, counted when
    /// it's drawn. `value` is how to write it, with `{pages}` for the count; English when `None`.
    PageCount {
        label: String,
        #[serde(default)]
        value: Option<String>,
    },
    /// A line of emphasis inside a section, such as a level's name.
    Subheading(String),
    /// A paragraph of small, grey text.
    Note(String),
    /// Something that happened: when, what, and any details beneath. `local` is when in the
    /// organization's timezone, shown under `at`.
    Event {
        at: String,
        #[serde(default)]
        local: Option<String>,
        title: String,
        details: Vec<String>,
    },
}

/// One piece of text on a line.
struct Run {
    x: f64,
    font: Font,
    size: f64,
    grey: bool,
    text: String,
}

/// One line of the trail: how far it is below the previous one, and what's on it.
struct Line {
    advance: f64,
    runs: Vec<Run>,
    /// Starts a block that shouldn't be split from the lines after it, such as a heading.
    keep_with_next: bool,
}

/// Adds the trail's pages after the document's last page.
pub fn append(document: &mut lopdf::Document, trail: &Trail) -> laravel::Result<()> {
    let lines = layout(trail, document.get_pages().len());
    let pages = paginate(&lines);
    let count = pages.len();

    let root = pages_root(document)?;

    let mut fonts = Fonts::new();
    let mut font_resources = Dictionary::new();
    let mut contents = Vec::with_capacity(count);
    for (index, lines) in pages.iter().enumerate() {
        let mut content = draw(document, &mut fonts, &mut font_resources, lines);
        content.push_str(&footer(
            document,
            &mut fonts,
            &mut font_resources,
            &trail.footer,
            index + 1,
            count,
        ));
        contents.push(content);
    }
    fonts.embed(document)?;
    let resources = document.add_object(dictionary! { "Font" => font_resources });

    let mut page_ids: Vec<ObjectId> = Vec::with_capacity(count);
    for content in contents {
        let content_id = document.add_object(Stream::new(Dictionary::new(), content.into_bytes()));
        let media_box: Vec<Object> = vec![0.into(), 0.into(), PAGE_WIDTH.into(), PAGE_HEIGHT.into()];
        page_ids.push(document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => root,
            // Set here, so nothing inherited from the document's page tree turns or crops them.
            "MediaBox" => media_box.clone(),
            "CropBox" => media_box,
            "Rotate" => 0,
            "Resources" => resources,
            "Contents" => content_id,
        }));
    }

    append_pages(document, &page_ids)
}

/// The root of the document's page tree, which added pages hang from.
pub(super) fn pages_root(document: &lopdf::Document) -> laravel::Result<ObjectId> {
    Ok(document
        .catalog()
        .and_then(|catalog| catalog.get(b"Pages"))
        .and_then(Object::as_reference)?)
}

/// Lists `pages`, already in the document, after its last page.
pub(super) fn append_pages(document: &mut lopdf::Document, pages: &[ObjectId]) -> laravel::Result<()> {
    let root = pages_root(document)?;
    let root = document.get_object_mut(root).and_then(Object::as_dict_mut)?;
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

/// A label with its value beside it, the value wrapped onto as many lines as it needs.
fn field_lines(label: &str, value: &str, mono: bool, value_width: f64) -> Vec<Line> {
    let font = if mono { Font::Mono } else { Font::Regular };
    wrap(value, font, 9.0, value_width)
        .into_iter()
        .enumerate()
        .map(|(index, text)| {
            let mut runs = vec![run(VALUE_X, font, 9.0, false, &text)];
            if index == 0 {
                runs.push(run(MARGIN, Font::Regular, 9.0, true, label));
            }
            Line {
                advance: if index == 0 { 15.0 } else { 11.0 },
                runs,
                keep_with_next: false,
            }
        })
        .collect()
}

fn layout(trail: &Trail, page_count: usize) -> Vec<Line> {
    let width = PAGE_WIDTH - 2.0 * MARGIN;
    let value_width = PAGE_WIDTH - MARGIN - VALUE_X;
    let mut lines = vec![Line {
        advance: 0.0,
        runs: vec![run(MARGIN, Font::Bold, 18.0, false, &trail.title)],
        keep_with_next: true,
    }];
    for (index, text) in wrap(&trail.subtitle, Font::Regular, 9.0, width).into_iter().enumerate() {
        lines.push(Line {
            advance: if index == 0 { 18.0 } else { 12.0 },
            runs: vec![run(MARGIN, Font::Regular, 9.0, true, &text)],
            keep_with_next: false,
        });
    }

    for section in &trail.sections {
        lines.push(Line {
            advance: 30.0,
            runs: vec![run(MARGIN, Font::Bold, 12.0, false, &section.heading)],
            keep_with_next: true,
        });

        for entry in &section.entries {
            match entry {
                Entry::Field { label, value, mono } => {
                    lines.extend(field_lines(label, value, *mono, value_width));
                }
                Entry::PageCount { label, .. } => {
                    let value = format!("{page_count}, followed by this audit trail");
                    lines.extend(field_lines(label, &value, false, value_width));
                }
                Entry::Subheading(text) => lines.push(Line {
                    advance: 20.0,
                    runs: vec![run(MARGIN, Font::Bold, 10.0, false, text)],
                    keep_with_next: true,
                }),
                Entry::Note(text) => {
                    for (index, text) in wrap(text, Font::Regular, 8.0, width).into_iter().enumerate() {
                        lines.push(Line {
                            advance: if index == 0 { 14.0 } else { 10.0 },
                            runs: vec![run(MARGIN, Font::Regular, 8.0, true, &text)],
                            keep_with_next: false,
                        });
                    }
                }
                Entry::Event {
                    at,
                    local,
                    title,
                    details,
                } => {
                    let titles = wrap(title, Font::Bold, 9.0, value_width);
                    let block_start = lines.len();
                    for (index, text) in titles.into_iter().enumerate() {
                        lines.push(Line {
                            advance: if index == 0 { 17.0 } else { 11.0 },
                            runs: vec![run(VALUE_X, Font::Bold, 9.0, false, &text)],
                            keep_with_next: true,
                        });
                    }
                    for detail in details {
                        for text in wrap(detail, Font::Regular, 8.5, value_width) {
                            lines.push(Line {
                                advance: 11.0,
                                runs: vec![run(VALUE_X, Font::Regular, 8.5, true, &text)],
                                keep_with_next: true,
                            });
                        }
                    }
                    // When, down the left of the event's first lines, with lines of its own if
                    // the event is shorter.
                    for (index, when) in std::iter::once(at).chain(local).enumerate() {
                        let when = run(MARGIN, Font::Mono, 7.5, true, when);
                        match lines.get_mut(block_start + index) {
                            Some(line) => line.runs.push(when),
                            None => lines.push(Line {
                                advance: 11.0,
                                runs: vec![when],
                                keep_with_next: true,
                            }),
                        }
                    }
                    // The event's last line may end a page.
                    if lines.len() > block_start
                        && let Some(last) = lines.last_mut()
                    {
                        last.keep_with_next = false;
                    }
                }
            }
        }
    }

    lines
}

fn run(x: f64, font: Font, size: f64, grey: bool, text: &str) -> Run {
    Run {
        x,
        font,
        size,
        grey,
        text: text.to_string(),
    }
}

/// Splits `text` into lines no wider than `width`, at spaces where it can and mid-word where a
/// word alone is too wide, such as a hash.
fn wrap(text: &str, font: Font, size: f64, width: f64) -> Vec<String> {
    let mut lines = Vec::new();

    for paragraph in text.split('\n') {
        let mut line = String::new();

        for word in paragraph.split(' ') {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if fonts::width(&candidate, font, size) <= width {
                line = candidate;
                continue;
            }

            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }

            for character in word.chars() {
                if !line.is_empty() && fonts::width(&format!("{line}{character}"), font, size) > width {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(character);
            }
        }

        lines.push(line);
    }

    lines
}

/// Fills pages from the top, moving a block that would be split to the next page.
fn paginate(lines: &[Line]) -> Vec<Vec<(f64, &Line)>> {
    let top = PAGE_HEIGHT - MARGIN;
    let bottom = MARGIN + FOOTER_SPACE;
    let mut pages: Vec<Vec<(f64, &Line)>> = vec![Vec::new()];
    let mut y = top;

    let mut index = 0;
    while index < lines.len() {
        // The block runs until a line that may end a page.
        let end = lines[index..]
            .iter()
            .position(|line| !line.keep_with_next)
            .map_or(lines.len(), |offset| index + offset + 1);
        let block = &lines[index..end];
        let page = pages.last_mut().expect("there's always a page");
        let first_on_page = page.is_empty();
        let height: f64 = block
            .iter()
            .enumerate()
            .map(|(offset, line)| {
                if offset == 0 && first_on_page {
                    0.0
                } else {
                    line.advance
                }
            })
            .sum();

        if !first_on_page && y - height < bottom {
            pages.push(Vec::new());
            y = top;
            continue;
        }

        for line in block {
            let page = pages.last_mut().expect("there's always a page");
            if !page.is_empty() {
                y -= line.advance;
            }
            // A block taller than a page carries on onto the next.
            if y < bottom {
                pages.push(Vec::new());
                y = top;
            }
            pages.last_mut().expect("there's always a page").push((y, line));
        }

        index = end;
    }

    pages
}

fn draw(
    document: &mut lopdf::Document,
    fonts: &mut Fonts,
    resources: &mut Dictionary,
    lines: &[(f64, &Line)],
) -> String {
    let mut content = String::new();

    for (y, line) in lines {
        for run in &line.runs {
            let grey = if run.grey { "0.4 g" } else { "0 g" };
            content.push_str(&format!("{grey}\n"));
            content.push_str(&text(
                document, fonts, resources, &run.text, run.font, run.size, run.x, *y,
            ));
        }
    }

    content
}

/// Draws `text`, adding the fonts it needs to the trail's resources.
#[allow(clippy::too_many_arguments)]
fn text(
    document: &mut lopdf::Document,
    fonts: &mut Fonts,
    resources: &mut Dictionary,
    text: &str,
    font: Font,
    size: f64,
    x: f64,
    y: f64,
) -> String {
    let (content, used) = fonts.draw(document, text, font, size, x, y);
    for (name, id) in used {
        resources.set(name, Object::Reference(id));
    }

    content
}

fn footer(
    document: &mut lopdf::Document,
    fonts: &mut Fonts,
    resources: &mut Dictionary,
    footer: &str,
    page: usize,
    count: usize,
) -> String {
    let number = format!("Page {page} of {count}");
    let size = 7.5;
    let number_x = PAGE_WIDTH - MARGIN - fonts::width(&number, Font::Regular, size);
    let available = number_x - MARGIN - 12.0;
    let footer = wrap(footer, Font::Regular, size, available)
        .into_iter()
        .next()
        .unwrap_or_default();

    let line = MARGIN + 12.0;
    let right = PAGE_WIDTH - MARGIN;
    let mut content = format!("0.75 G 0.5 w {MARGIN} {line:.2} m {right} {line:.2} l S\n0.4 g\n");
    content.push_str(&text(
        document,
        fonts,
        resources,
        &footer,
        Font::Regular,
        size,
        MARGIN,
        MARGIN,
    ));
    content.push_str(&text(
        document,
        fonts,
        resources,
        &number,
        Font::Regular,
        size,
        number_x,
        MARGIN,
    ));

    content
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signing::stamp::tests::blank_pdf;

    fn trail(events: usize) -> Trail {
        Trail {
            title: "Audit trail".into(),
            subtitle: "Everything that happened to “Q3 contract”.".into(),
            sections: vec![Section {
                heading: "Events".into(),
                entries: (0..events)
                    .map(|index| Entry::Event {
                        at: "2026-12-08T10:00:00Z".into(),
                        local: None,
                        title: format!("Ada Lovelace approved and signed ({index})"),
                        details: vec!["Level 1 · Signature 3f7a…".into()],
                    })
                    .collect(),
            }],
            footer: "Paperless · workflow 1234".into(),
            language: "en".into(),
            rtl: false,
        }
    }

    #[test]
    fn the_trail_follows_the_documents_pages() {
        let mut document = lopdf::Document::load_mem(&blank_pdf(200, 100, 90)).unwrap();
        append(&mut document, &trail(3)).unwrap();

        let pages = document.get_pages();
        assert_eq!(pages.len(), 2);

        let page = document.get_dictionary(pages[&2]).unwrap();
        assert_eq!(page.get(b"Rotate").unwrap().as_i64().unwrap(), 0);

        let content = fonts::page_text(&document, pages[&2]);
        assert!(content.contains("Audit trail\n"), "{content}");
        assert!(content.contains("Ada Lovelace approved and signed (2)\n"));
        assert!(content.contains("Page 1 of 1\n"));
    }

    #[test]
    fn long_trails_run_onto_more_pages() {
        let mut document = lopdf::Document::load_mem(&blank_pdf(200, 100, 0)).unwrap();
        append(&mut document, &trail(120)).unwrap();

        let pages = document.get_pages();
        assert!(pages.len() > 3);
        let last = fonts::page_text(&document, pages[&(pages.len() as u32)]);
        assert!(last.contains(&format!("Page {} of {}\n", pages.len() - 1, pages.len() - 1)));
    }

    #[test]
    fn a_long_unbroken_reason_wraps_inside_the_page() {
        let word = "x".repeat(1000);
        let lines = wrap(
            &format!("Reason: {word}"),
            Font::Regular,
            9.0,
            PAGE_WIDTH - 2.0 * MARGIN,
        );

        assert!(lines.len() > 1);
        assert!(
            lines
                .iter()
                .all(|line| fonts::width(line, Font::Regular, 9.0) <= PAGE_WIDTH - 2.0 * MARGIN)
        );
    }

    #[test]
    fn wrapping_keeps_lines_inside_the_width() {
        let hash = "a".repeat(64);
        let lines = wrap(&format!("Signature {hash}"), Font::Mono, 9.0, 200.0);

        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| fonts::width(line, Font::Mono, 9.0) <= 200.0));
        assert_eq!(lines.concat().replace(' ', ""), format!("Signature{hash}"));
    }

    #[test]
    fn names_in_other_scripts_print_as_written() {
        let mut document = lopdf::Document::load_mem(&blank_pdf(200, 100, 0)).unwrap();
        let trail = Trail {
            title: "Audit trail".into(),
            subtitle: "How “ކޮންޓްރެކްޓް 2026” was approved.".into(),
            sections: vec![Section {
                heading: "Signatories".into(),
                entries: vec![
                    Entry::Field {
                        label: "Signed by".into(),
                        value: "ޢަލީ މުޙައްމަދު <ali@example.com>".into(),
                        mono: false,
                    },
                    Entry::Field {
                        label: "Witness".into(),
                        value: "Αθηνά Ιβάνοβα (Афина)".into(),
                        mono: false,
                    },
                ],
            }],
            footer: "Paperless".into(),
            language: "en".into(),
            rtl: false,
        };
        append(&mut document, &trail).unwrap();

        if let Ok(path) = std::env::var("PAPERLESS_SAMPLE_TRAIL") {
            document.save(path).unwrap();
        }

        let text = fonts::page_text(&document, document.get_pages()[&2]);
        assert!(text.contains("Αθηνά Ιβάνοβα (Афина)\n"), "{text}");
        // Right-to-left text is drawn, and so read back, from its last character to its first;
        // viewers put it back in reading order when it's copied.
        let drawn = |text: &str| text.chars().rev().collect::<String>();
        for word in ["ޢަލީ", "މުޙައްމަދު", "ކޮންޓްރެކްޓް"] {
            assert!(text.contains(&drawn(word)), "{word} in {text}");
        }
        assert!(!text.contains('?'), "{text}");
    }
}
