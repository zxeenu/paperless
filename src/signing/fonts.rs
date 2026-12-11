//! Text in signed copies, in fonts embedded in the PDF: Latin, Greek and Cyrillic in Noto Sans,
//! and Thaana in Faruma (which has one weight, so bold Thaana is regular), laid out right to left with its vowel marks placed by
//! the font's own rules (shaped with rustybuzz, ordered with the Unicode bidi algorithm). Only the
//! letters a copy uses are embedded. A character none of the fonts has prints as `?`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::ops::Range;
use std::sync::LazyLock;

use lopdf::{Dictionary, Object, ObjectId, Stream, dictionary};
use rustybuzz::{Direction, Face, UnicodeBuffer};
use subsetter::GlyphRemapper;
use unicode_bidi::BidiInfo;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Regular,
    Bold,
    /// For ids and hashes.
    Mono,
}

/// The fonts, in the order of [`FACES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum FontFile {
    Sans,
    SansBold,
    Mono,
    Thaana,
}

const FONT_FILES: [FontFile; 4] = [FontFile::Sans, FontFile::SansBold, FontFile::Mono, FontFile::Thaana];

impl FontFile {
    fn bytes(self) -> &'static [u8] {
        match self {
            FontFile::Sans => include_bytes!("../../resources/fonts/NotoSans-Regular.ttf"),
            FontFile::SansBold => include_bytes!("../../resources/fonts/NotoSans-Bold.ttf"),
            FontFile::Mono => include_bytes!("../../resources/fonts/NotoSansMono-Regular.ttf"),
            FontFile::Thaana => include_bytes!("../../resources/fonts/Faruma.ttf"),
        }
    }

    fn postscript_name(self) -> &'static str {
        match self {
            FontFile::Sans => "NotoSans-Regular",
            FontFile::SansBold => "NotoSans-Bold",
            FontFile::Mono => "NotoSansMono-Regular",
            FontFile::Thaana => "Faruma",
        }
    }

    /// Its name in a page's resources.
    fn resource(self) -> &'static str {
        match self {
            FontFile::Sans => "PaperlessSans",
            FontFile::SansBold => "PaperlessSansBold",
            FontFile::Mono => "PaperlessMono",
            FontFile::Thaana => "PaperlessThaana",
        }
    }

    fn face(self) -> &'static Face<'static> {
        &FACES[self as usize]
    }
}

static FACES: LazyLock<Vec<Face<'static>>> = LazyLock::new(|| {
    FONT_FILES
        .iter()
        .map(|file| Face::from_slice(file.bytes(), 0).expect("the bundled fonts are valid"))
        .collect()
});

impl Style {
    /// The font for characters of the Latin, Greek and Cyrillic scripts.
    fn main(self) -> FontFile {
        match self {
            Style::Regular => FontFile::Sans,
            Style::Bold => FontFile::SansBold,
            Style::Mono => FontFile::Mono,
        }
    }

    fn thaana(self) -> FontFile {
        FontFile::Thaana
    }

    /// The font that draws `character`, if any does.
    fn font_for(self, character: char) -> Option<FontFile> {
        [self.main(), self.thaana()]
            .into_iter()
            .find(|font| font.face().glyph_index(character).is_some())
    }
}

/// A glyph placed on a line, in ems from the line's start (1.0 is the font size).
#[derive(Debug)]
struct Glyph {
    font: FontFile,
    id: u16,
    x: f64,
    y: f64,
    /// The text it stands for, for copying and searching; empty after a cluster's first glyph.
    text: String,
}

/// A line of text shaped and in display order.
#[derive(Debug)]
struct Shaped {
    glyphs: Vec<Glyph>,
    /// Its width, in ems.
    width: f64,
}

/// How wide `text` is at `size` points.
pub fn width(text: &str, style: Style, size: f64) -> f64 {
    shape(text, style).width * size
}

fn shape(text: &str, style: Style) -> Shaped {
    let text: String = text
        .chars()
        .map(|character| if character.is_control() { ' ' } else { character })
        .collect();
    let mut shaped = Shaped {
        glyphs: Vec::new(),
        width: 0.0,
    };
    if text.is_empty() {
        return shaped;
    }

    // Signed copies are written in English, so each line runs left to right, with any
    // right-to-left stretch, such as a Thaana name, drawn right to left within it.
    let bidi = BidiInfo::new(&text, Some(unicode_bidi::Level::ltr()));
    for paragraph in &bidi.paragraphs {
        let (levels, runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
        for run in runs {
            let right_to_left = levels[run.start].is_rtl();
            let mut pieces = font_pieces(&text, run, style);
            if right_to_left {
                pieces.reverse();
            }
            for (font, range) in pieces {
                place(&mut shaped, font, &text[range], right_to_left);
            }
        }
    }

    shaped
}

/// `run` split where the font changes, in reading order. Spaces and marks stay with the letters
/// before them, so a word in one script is shaped as one.
fn font_pieces(text: &str, run: Range<usize>, style: Style) -> Vec<(FontFile, Range<usize>)> {
    let mut pieces: Vec<(FontFile, Range<usize>)> = Vec::new();

    for (offset, character) in text[run.clone()].char_indices() {
        let start = run.start + offset;
        let end = start + character.len_utf8();
        let previous = pieces.last().map(|(font, _)| *font);
        let joins_previous = character.is_whitespace() || is_mark(character);
        let font = match previous {
            Some(font) if joins_previous && font.face().glyph_index(character).is_some() => font,
            _ => style.font_for(character).unwrap_or_else(|| style.main()),
        };

        match pieces.last_mut() {
            Some((last, range)) if *last == font => range.end = end,
            _ => pieces.push((font, start..end)),
        }
    }

    pieces
}

/// Combining marks, such as Thaana's vowel signs, which sit on the letter before them.
fn is_mark(character: char) -> bool {
    matches!(character, '\u{0300}'..='\u{036F}' | '\u{07A6}'..='\u{07B0}')
}

/// Shapes `text` in `font` and adds its glyphs at the end of the line.
fn place(shaped: &mut Shaped, font: FontFile, text: &str, right_to_left: bool) {
    let face = font.face();
    // What the font can't draw becomes a question mark, as before.
    let drawable: String = text
        .chars()
        .map(|character| {
            if character == ' ' || face.glyph_index(character).is_some() {
                character
            } else {
                '?'
            }
        })
        .collect();

    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(&drawable);
    buffer.set_direction(if right_to_left {
        Direction::RightToLeft
    } else {
        Direction::LeftToRight
    });
    buffer.guess_segment_properties();
    let output = rustybuzz::shape(face, &[], buffer);

    let units = f64::from(face.units_per_em());
    let infos = output.glyph_infos();
    let mut cluster_starts: Vec<usize> = infos.iter().map(|info| info.cluster as usize).collect();
    cluster_starts.sort_unstable();
    cluster_starts.dedup();
    let cluster_text = |start: usize| {
        let end = cluster_starts
            .iter()
            .find(|&&next| next > start)
            .copied()
            .unwrap_or(drawable.len());
        drawable.get(start..end).unwrap_or_default()
    };

    // Each glyph stands for the character the font draws with it, such as a letter and its vowel
    // mark (which right-to-left shaping puts in either order); where glyphs and characters don't
    // match one for one, the first glyph stands for the whole cluster.
    let mut texts = vec![String::new(); infos.len()];
    for &start in &cluster_starts {
        let members: Vec<usize> = (0..infos.len())
            .filter(|&index| infos[index].cluster as usize == start)
            .collect();
        let text = cluster_text(start);
        let mut characters: Vec<Option<char>> = text.chars().map(Some).collect();
        let matched: Option<Vec<char>> = members
            .iter()
            .map(|&member| {
                let slot = characters.iter_mut().find(|slot| {
                    slot.is_some_and(|character| {
                        face.glyph_index(character).map(|glyph| u32::from(glyph.0)) == Some(infos[member].glyph_id)
                    })
                })?;
                slot.take()
            })
            .collect();

        match matched {
            Some(matched) if characters.iter().all(Option::is_none) => {
                for (member, character) in members.iter().zip(matched) {
                    texts[*member] = character.to_string();
                }
            }
            _ => {
                if let Some(first) = members.first() {
                    texts[*first] = text.to_string();
                }
            }
        }
    }

    let mut x = shaped.width;
    for ((info, position), text) in infos.iter().zip(output.glyph_positions()).zip(texts) {
        shaped.glyphs.push(Glyph {
            font,
            id: u16::try_from(info.glyph_id).unwrap_or(0),
            x: x + f64::from(position.x_offset) / units,
            y: f64::from(position.y_offset) / units,
            text,
        });
        x += f64::from(position.x_advance) / units;
    }
    shaped.width = x;
}

/// The fonts of one PDF: what's been drawn with each, embedded at the end as subsets.
#[derive(Default)]
pub struct Fonts {
    used: BTreeMap<FontFile, Used>,
}

struct Used {
    id: ObjectId,
    glyphs: GlyphRemapper,
    /// The font's own glyph id for each new one, by new id.
    old_ids: Vec<u16>,
    /// What each new glyph id stands for.
    text: BTreeMap<u16, String>,
}

impl Fonts {
    pub fn new() -> Self {
        Self::default()
    }

    /// Content that draws `text` with its left end at `x`, its baseline at `y`, in the current
    /// colour. Returns it with the fonts it needs, as page resource names and object ids.
    pub fn draw(
        &mut self,
        document: &mut lopdf::Document,
        text: &str,
        style: Style,
        size: f64,
        x: f64,
        y: f64,
    ) -> (String, Vec<(&'static str, ObjectId)>) {
        let shaped = shape(text, style);
        let mut content = String::from("BT\n");
        let mut current = None;
        let mut fonts = Vec::new();

        for glyph in &shaped.glyphs {
            let used = self.used.entry(glyph.font).or_insert_with(|| Used {
                id: document.new_object_id(),
                glyphs: GlyphRemapper::new(),
                old_ids: vec![0],
                text: BTreeMap::new(),
            });
            if current != Some(glyph.font) {
                current = Some(glyph.font);
                let _ = writeln!(content, "/{} {size:.2} Tf", glyph.font.resource());
                if !fonts.iter().any(|(name, _)| *name == glyph.font.resource()) {
                    fonts.push((glyph.font.resource(), used.id));
                }
            }

            let id = used.glyphs.remap(glyph.id);
            if usize::from(id) == used.old_ids.len() {
                used.old_ids.push(glyph.id);
            }
            if !glyph.text.is_empty() {
                used.text.entry(id).or_insert_with(|| glyph.text.clone());
            }
            let _ = writeln!(
                content,
                "1 0 0 1 {:.3} {:.3} Tm <{id:04X}> Tj",
                x + glyph.x * size,
                y + glyph.y * size
            );
        }

        content.push_str("ET\n");
        (content, fonts)
    }

    /// Adds every font something was drawn with, as the subset it needs.
    pub fn embed(self, document: &mut lopdf::Document) -> laravel::Result<()> {
        for (font, used) in self.used {
            let face = font.face();
            let subset = subsetter::subset(font.bytes(), 0, &used.glyphs).map_err(|error| {
                laravel::Error::msg(format!("couldn't subset {}: {error:?}", font.postscript_name()))
            })?;
            let units = f64::from(face.units_per_em());
            let scale = |value: i16| (f64::from(value) * 1000.0 / units).round() as i64;

            let old_ids = &used.old_ids;
            let widths: Vec<Object> = old_ids
                .iter()
                .map(|&old| {
                    let advance = face.glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(old)).unwrap_or(0);
                    Object::Integer((f64::from(advance) * 1000.0 / units).round() as i64)
                })
                .collect();

            let name = format!("{}+{}", subset_tag(old_ids), font.postscript_name());
            let file_id = document.add_object(
                Stream::new(dictionary! { "Length1" => subset.len() as i64 }, subset).with_compression(true),
            );
            let bounds = face.global_bounding_box();
            let descriptor = document.add_object(dictionary! {
                "Type" => "FontDescriptor",
                "FontName" => Object::Name(name.clone().into_bytes()),
                "Flags" => 4,
                "FontBBox" => vec![
                    scale(bounds.x_min).into(),
                    scale(bounds.y_min).into(),
                    scale(bounds.x_max).into(),
                    scale(bounds.y_max).into(),
                ],
                "ItalicAngle" => 0,
                "Ascent" => scale(face.ascender()),
                "Descent" => scale(face.descender()),
                "CapHeight" => scale(face.capital_height().unwrap_or(face.ascender())),
                "StemV" => 80,
                "FontFile2" => file_id,
            });
            let cid_font = document.add_object(dictionary! {
                "Type" => "Font",
                "Subtype" => "CIDFontType2",
                "BaseFont" => Object::Name(name.clone().into_bytes()),
                "CIDSystemInfo" => dictionary! {
                    "Registry" => Object::string_literal("Adobe"),
                    "Ordering" => Object::string_literal("Identity"),
                    "Supplement" => 0,
                },
                "FontDescriptor" => descriptor,
                "W" => vec![Object::Integer(0), Object::Array(widths)],
                "CIDToGIDMap" => "Identity",
            });
            let to_unicode = document.add_object(Stream::new(Dictionary::new(), to_unicode(&used.text).into_bytes()));

            document.objects.insert(
                used.id,
                Object::Dictionary(dictionary! {
                    "Type" => "Font",
                    "Subtype" => "Type0",
                    "BaseFont" => Object::Name(name.into_bytes()),
                    "Encoding" => "Identity-H",
                    "DescendantFonts" => vec![Object::Reference(cid_font)],
                    "ToUnicode" => to_unicode,
                }),
            );
        }

        Ok(())
    }
}

/// The six capital letters that mark an embedded subset, from the glyphs it holds.
fn subset_tag(glyphs: &[u16]) -> String {
    let mut hash: u32 = 2166136261;
    for glyph in glyphs {
        for byte in glyph.to_be_bytes() {
            hash = (hash ^ u32::from(byte)).wrapping_mul(16777619);
        }
    }

    (0..6)
        .map(|index| char::from(b'A' + ((hash >> (index * 5)) % 26) as u8))
        .collect()
}

/// A CMap from glyph ids to the text they stand for.
fn to_unicode(text: &BTreeMap<u16, String>) -> String {
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<_> = text.iter().collect();
    for chunk in entries.chunks(100) {
        let _ = writeln!(cmap, "{} beginbfchar", chunk.len());
        for (id, text) in chunk {
            let utf16: String = text.encode_utf16().map(|unit| format!("{unit:04X}")).collect();
            let _ = writeln!(cmap, "<{id:04X}> <{utf16}>");
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");

    cmap
}

/// A page's text as a viewer would copy it, read back through the text maps of the fonts
/// embedded here: one line per piece of text drawn, in the order drawn. For checking signed
/// copies.
pub fn page_text(document: &lopdf::Document, page_id: ObjectId) -> String {
    let maps: BTreeMap<Vec<u8>, BTreeMap<u16, String>> = document
        .get_page_fonts(page_id)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(name, font)| {
            let stream = document
                .get_object(font.get(b"ToUnicode").ok()?.as_reference().ok()?)
                .ok()?
                .as_stream()
                .ok()?;
            let cmap = stream.decompressed_content().unwrap_or_else(|_| stream.content.clone());
            Some((name, read_cmap(&String::from_utf8_lossy(&cmap))))
        })
        .collect();

    let content = lopdf::content::Content::decode(&document.get_page_content(page_id))
        .unwrap_or(lopdf::content::Content { operations: Vec::new() });
    let mut text = String::new();
    let mut map = None;
    for operation in content.operations {
        match operation.operator.as_str() {
            "Tf" => {
                map = operation
                    .operands
                    .first()
                    .and_then(|name| name.as_name().ok())
                    .and_then(|name| maps.get(name))
            }
            "Tj" => {
                if let (Some(map), Some(Object::String(bytes, _))) = (map, operation.operands.first()) {
                    for code in bytes.chunks(2) {
                        let code = u16::from_be_bytes([code[0], *code.get(1).unwrap_or(&0)]);
                        text.push_str(map.get(&code).map_or("", String::as_str));
                    }
                }
            }
            "ET" => text.push('\n'),
            _ => {}
        }
    }

    text
}

/// The entries of a CMap written by [`to_unicode`].
fn read_cmap(cmap: &str) -> BTreeMap<u16, String> {
    cmap.lines()
        .filter_map(|line| {
            let (code, text) = line.strip_prefix('<')?.split_once("> <")?;
            let code = u16::from_str_radix(code, 16).ok()?;
            let units: Vec<u16> = text
                .trim_end_matches('>')
                .as_bytes()
                .chunks(4)
                .filter_map(|unit| u16::from_str_radix(std::str::from_utf8(unit).ok()?, 16).ok())
                .collect();
            Some((code, String::from_utf16_lossy(&units)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts_of(text: &str) -> Vec<FontFile> {
        let mut fonts: Vec<FontFile> = shape(text, Style::Regular)
            .glyphs
            .iter()
            .map(|glyph| glyph.font)
            .collect();
        fonts.dedup();
        fonts
    }

    #[test]
    fn each_script_gets_a_font_that_has_it() {
        assert_eq!(fonts_of("Ada Lovelace"), [FontFile::Sans]);
        assert_eq!(fonts_of("Αθηνά Ιβάνοβα"), [FontFile::Sans]);
        assert_eq!(fonts_of("ޢަލީ މުޙައްމަދު"), [FontFile::Thaana]);
        assert_eq!(fonts_of("Ali ޢަލީ"), [FontFile::Sans, FontFile::Thaana]);
    }

    #[test]
    fn thaana_reads_right_to_left_with_its_marks_on_their_letters() {
        // ޢަލީ: ain with abafili, then laamu with eebeefili.
        let shaped = shape("ޢަލީ", Style::Regular);
        let x_of = |text: &str| {
            shaped
                .glyphs
                .iter()
                .find(|glyph| glyph.text == text)
                .unwrap_or_else(|| panic!("{text} drawn"))
                .x
        };

        // The first letter is on the right.
        assert!(x_of("ލ") < x_of("ޢ"));
        // Each mark sits over its own letter rather than taking room of its own.
        assert!((x_of("\u{7A6}") - x_of("ޢ")).abs() < 0.6);
        assert!((x_of("\u{7A9}") - x_of("ލ")).abs() < 0.6);
        // Read back in drawing order, the letters come out with their own marks.
        let read: String = shaped.glyphs.iter().map(|glyph| glyph.text.as_str()).collect();
        assert_eq!(read, "\u{7A9}ލ\u{7A6}ޢ");
    }

    #[test]
    fn mixed_lines_keep_each_part_in_its_own_direction() {
        // English first, then a Thaana name: the English stays on the left, reading left to right,
        // and the name reads right to left after it.
        let shaped = shape("Signed by ޢަލީ", Style::Regular);
        let x_of = |text: &str| shaped.glyphs.iter().find(|glyph| glyph.text == text).expect("drawn").x;
        assert_eq!(shaped.glyphs[0].text, "S");
        assert!(x_of("y") < x_of("ލ"));
        assert!(x_of("ލ") < x_of("ޢ"));
    }

    #[test]
    fn a_line_starting_in_thaana_still_reads_left_to_right() {
        // "ޢަލީ approved": the name comes first, on the left, drawn right to left.
        let shaped = shape("ޢަލީ approved", Style::Regular);
        let x_of = |text: &str| shaped.glyphs.iter().find(|glyph| glyph.text == text).expect("drawn").x;
        assert!(x_of("ލ") < x_of("ޢ"));
        assert!(x_of("ޢ") < x_of("a"));
    }

    #[test]
    fn what_no_font_has_prints_as_a_question_mark() {
        let shaped = shape("合同", Style::Regular);
        assert!(shaped.glyphs.iter().all(|glyph| glyph.text == "?"));
    }

    #[test]
    fn the_embedded_fonts_hold_only_what_was_drawn_and_map_back_to_text() {
        let mut document = lopdf::Document::with_version("1.7");
        let mut fonts = Fonts::new();
        let (content, used) = fonts.draw(&mut document, "Ada ޢަލީ", Style::Regular, 10.0, 50.0, 700.0);
        fonts.embed(&mut document).unwrap();

        assert_eq!(used.len(), 2);
        assert!(content.contains("/PaperlessSans 10.00 Tf"));
        assert!(content.contains("/PaperlessThaana 10.00 Tf"));
        for (_, id) in used {
            let font = document.get_dictionary(id).unwrap();
            assert_eq!(font.get(b"Subtype").unwrap().as_name().unwrap(), b"Type0");
            let to_unicode = document
                .get_object(font.get(b"ToUnicode").unwrap().as_reference().unwrap())
                .unwrap()
                .as_stream()
                .unwrap();
            let cmap = String::from_utf8_lossy(&to_unicode.content).into_owned();
            assert!(cmap.contains("beginbfchar"));
        }
        let size: usize = document
            .objects
            .values()
            .filter_map(|object| object.as_stream().ok())
            .map(|stream| stream.content.len())
            .sum();
        assert!(size < 60_000, "subsets, not whole fonts: {size} bytes");
    }
}
