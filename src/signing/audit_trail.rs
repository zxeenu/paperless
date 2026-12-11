//! Pages added to the end of a signed copy, recording everything that happened on the way to its
//! approval. Plain text in the PDF's standard fonts, so any viewer shows it and it can be searched.

use lopdf::{Dictionary, Object, ObjectId, Stream, dictionary};

use super::stamp::escape;

const PAGE_WIDTH: f64 = 595.0;
const PAGE_HEIGHT: f64 = 842.0;
const MARGIN: f64 = 50.0;
const FOOTER_SPACE: f64 = 30.0;
/// Where values start, after their labels.
const VALUE_X: f64 = MARGIN + 130.0;

pub struct Trail {
    pub title: String,
    pub subtitle: String,
    pub sections: Vec<Section>,
    /// Shown at the foot of every trail page, before its page number.
    pub footer: String,
}

pub struct Section {
    pub heading: String,
    pub entries: Vec<Entry>,
}

pub enum Entry {
    /// A label and its value side by side; `mono` for ids and hashes.
    Field { label: String, value: String, mono: bool },
    /// A line of emphasis inside a section, such as a level's name.
    Subheading(String),
    /// A paragraph of small, grey text.
    Note(String),
    /// Something that happened: when, what, and any details beneath.
    Event {
        at: String,
        title: String,
        details: Vec<String>,
    },
}

#[derive(Clone, Copy)]
enum Font {
    Regular,
    Bold,
    Mono,
}

impl Font {
    fn resource(self) -> &'static str {
        match self {
            Font::Regular => "PaperlessTrailRegular",
            Font::Bold => "PaperlessTrailBold",
            Font::Mono => "PaperlessTrailMono",
        }
    }

    fn base_font(self) -> &'static str {
        match self {
            Font::Regular => "Helvetica",
            Font::Bold => "Helvetica-Bold",
            Font::Mono => "Courier",
        }
    }

    /// The width of `text` at `size` points.
    fn width(self, text: &str, size: f64) -> f64 {
        let units: u32 = text
            .chars()
            .map(|character| match self {
                Font::Mono => 600,
                // Bold is a little wider; this keeps wrapped lines inside the margin.
                Font::Bold => helvetica_width(character) * 108 / 100,
                Font::Regular => helvetica_width(character),
            })
            .sum();

        f64::from(units) * size / 1000.0
    }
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
    let pdf_error = |error: lopdf::Error| laravel::Error::msg(format!("{error}"));

    let lines = layout(trail);
    let pages = paginate(&lines);
    let count = pages.len();

    let mut fonts = Dictionary::new();
    for font in [Font::Regular, Font::Bold, Font::Mono] {
        let id = document.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => font.base_font(),
            "Encoding" => "WinAnsiEncoding",
        });
        fonts.set(font.resource(), Object::Reference(id));
    }
    let resources = document.add_object(dictionary! { "Font" => fonts });

    let root = document
        .catalog()
        .and_then(|catalog| catalog.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(pdf_error)?;

    let mut page_ids: Vec<ObjectId> = Vec::with_capacity(count);
    for (index, lines) in pages.iter().enumerate() {
        let mut content = draw(lines);
        content.push_str(&footer(&trail.footer, index + 1, count));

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

    let root = document
        .get_object_mut(root)
        .and_then(Object::as_dict_mut)
        .map_err(pdf_error)?;
    let mut kids = root
        .get(b"Kids")
        .and_then(Object::as_array)
        .cloned()
        .unwrap_or_default();
    kids.extend(page_ids.into_iter().map(Object::Reference));
    let total = root.get(b"Count").and_then(Object::as_i64).unwrap_or(0) + count as i64;
    root.set("Kids", kids);
    root.set("Count", total);

    Ok(())
}

fn layout(trail: &Trail) -> Vec<Line> {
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
                    let font = if *mono { Font::Mono } else { Font::Regular };
                    for (index, text) in wrap(value, font, 9.0, value_width).into_iter().enumerate() {
                        let mut runs = vec![run(VALUE_X, font, 9.0, false, &text)];
                        if index == 0 {
                            runs.push(run(MARGIN, Font::Regular, 9.0, true, label));
                        }
                        lines.push(Line {
                            advance: if index == 0 { 15.0 } else { 11.0 },
                            runs,
                            keep_with_next: false,
                        });
                    }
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
                Entry::Event { at, title, details } => {
                    let titles = wrap(title, Font::Bold, 9.0, value_width);
                    let block_start = lines.len();
                    for (index, text) in titles.into_iter().enumerate() {
                        let mut runs = vec![run(VALUE_X, Font::Bold, 9.0, false, &text)];
                        if index == 0 {
                            runs.push(run(MARGIN, Font::Mono, 7.5, true, at));
                        }
                        lines.push(Line {
                            advance: if index == 0 { 17.0 } else { 11.0 },
                            runs,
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
            if font.width(&candidate, size) <= width {
                line = candidate;
                continue;
            }

            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }

            for character in word.chars() {
                if !line.is_empty() && font.width(&format!("{line}{character}"), size) > width {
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

fn draw(lines: &[(f64, &Line)]) -> String {
    let mut content = String::new();

    for (y, line) in lines {
        for run in &line.runs {
            let grey = if run.grey { "0.4 g" } else { "0 g" };
            content.push_str(&format!(
                "BT /{} {:.1} Tf {grey} {:.2} {:.2} Td ({}) Tj ET\n",
                run.font.resource(),
                run.size,
                run.x,
                y,
                escape(&run.text)
            ));
        }
    }

    content
}

fn footer(text: &str, page: usize, count: usize) -> String {
    let number = format!("Page {page} of {count}");
    let size = 7.5;
    let number_x = PAGE_WIDTH - MARGIN - Font::Regular.width(&number, size);
    let available = number_x - MARGIN - 12.0;
    let text = wrap(text, Font::Regular, size, available)
        .into_iter()
        .next()
        .unwrap_or_default();

    format!(
        "0.75 G 0.5 w {MARGIN} {line:.2} m {right} {line:.2} l S\n\
         BT /{font} {size} Tf 0.4 g {MARGIN} {y} Td ({}) Tj ET\n\
         BT /{font} {size} Tf 0.4 g {number_x:.2} {y} Td ({}) Tj ET\n",
        escape(&text),
        escape(&number),
        line = MARGIN + 12.0,
        right = PAGE_WIDTH - MARGIN,
        font = Font::Regular.resource(),
        y = MARGIN,
    )
}

/// Helvetica's advance widths, in thousandths of an em, from its standard font metrics.
fn helvetica_width(character: char) -> u32 {
    const PRINTABLE: [u32; 95] = [
        278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, // space–/
        556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // 0–9
        278, 278, 584, 584, 584, 556, 1015, // :–@
        667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667,
        944, 667, 667, 611, // A–Z
        278, 278, 278, 469, 556, 333, // [–`
        556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500,
        722, 500, 500, 500, // a–z
        334, 260, 334, 584, // {–~
    ];

    match character {
        ' '..='~' => PRINTABLE[character as usize - 32],
        _ => 556,
    }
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
                        title: format!("Ada Lovelace approved and signed ({index})"),
                        details: vec!["Level 1 · Signature 3f7a…".into()],
                    })
                    .collect(),
            }],
            footer: "Paperless · workflow 1234".into(),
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

        let content = String::from_utf8_lossy(&document.get_page_content(pages[&2])).into_owned();
        assert!(content.contains("(Audit trail) Tj"));
        assert!(content.contains("(Ada Lovelace approved and signed \\(2\\)) Tj"));
        assert!(content.contains("(Page 1 of 1) Tj"));
    }

    #[test]
    fn long_trails_run_onto_more_pages() {
        let mut document = lopdf::Document::load_mem(&blank_pdf(200, 100, 0)).unwrap();
        append(&mut document, &trail(120)).unwrap();

        let pages = document.get_pages();
        assert!(pages.len() > 3);
        let last = String::from_utf8_lossy(&document.get_page_content(pages[&(pages.len() as u32)])).into_owned();
        assert!(last.contains(&format!("(Page {} of {}) Tj", pages.len() - 1, pages.len() - 1)));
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
                .all(|line| Font::Regular.width(line, 9.0) <= PAGE_WIDTH - 2.0 * MARGIN)
        );
    }

    #[test]
    fn wrapping_keeps_lines_inside_the_width() {
        let hash = "a".repeat(64);
        let lines = wrap(&format!("Signature {hash}"), Font::Mono, 9.0, 200.0);

        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| Font::Mono.width(line, 9.0) <= 200.0));
        assert_eq!(lines.concat().replace(' ', ""), format!("Signature{hash}"));
    }
}
