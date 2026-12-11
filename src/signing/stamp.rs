//! Drawing signatures and dates onto a PDF's pages, without changing anything already there.

use std::io::{Cursor, Write};

use flate2::Compression;
use flate2::write::ZlibEncoder;
use lopdf::{Dictionary, Object, ObjectId, Stream, dictionary};

const FONT_NAME: &str = "PaperlessHelvetica";

/// One box to fill, placed as the signatory saw it: fractions of the page as displayed, measured
/// from its top-left corner, so a page's `/Rotate` and crop are already applied.
pub struct Stamp<'a> {
    /// 1-based.
    pub page: u32,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Clockwise, in degrees, around the box's centre.
    pub rotation: f64,
    pub content: StampContent<'a>,
}

pub enum StampContent<'a> {
    /// PNG bytes, fitted inside the box keeping their proportions.
    Image(&'a [u8]),
    /// One line of text, sized to fit the box.
    Text(String),
}

/// Draws every stamp over its page. Stamps for pages the document doesn't have are ignored.
pub fn stamp(document: &mut lopdf::Document, stamps: &[Stamp<'_>]) -> laravel::Result<()> {
    let pages = document.get_pages();
    let font_id = document.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });

    for page_number in pages.keys() {
        let on_page: Vec<&Stamp> = stamps.iter().filter(|stamp| stamp.page == *page_number).collect();
        if on_page.is_empty() {
            continue;
        }

        let page_id = pages[page_number];
        let view = PageView::of(document, page_id)?;
        let mut content = Vec::new();

        for (index, stamp) in on_page.iter().enumerate() {
            let frame = view.box_frame(stamp);

            match &stamp.content {
                StampContent::Image(png) => {
                    let image = embed_png(document, png)?;
                    let name = format!("PaperlessStamp{index}");
                    add_resource(document, page_id, "XObject", &name, image.id)?;

                    let (box_width, box_height) = view.box_size(stamp);
                    let scale = (box_width / image.width).min(box_height / image.height);
                    let (width, height) = (image.width * scale, image.height * scale);
                    let (left, bottom) = ((box_width - width) / 2.0, (box_height - height) / 2.0);

                    writeln!(
                        content,
                        "q {} cm {width:.4} 0 0 {height:.4} {left:.4} {bottom:.4} cm /{name} Do Q",
                        frame.operands()
                    )?;
                }
                StampContent::Text(text) => {
                    add_resource(document, page_id, "Font", FONT_NAME, font_id)?;

                    let (box_width, box_height) = view.box_size(stamp);
                    // Helvetica's characters average about half an em wide.
                    let size = (box_height * 0.6)
                        .min(box_width / (text.chars().count().max(1) as f64 * 0.55))
                        .max(4.0);
                    let baseline = (box_height - size * 0.7) / 2.0;

                    writeln!(
                        content,
                        "q {} cm BT /{FONT_NAME} {size:.2} Tf 0 g 2 {baseline:.4} Td ({}) Tj ET Q",
                        frame.operands(),
                        escape(text)
                    )?;
                }
            }
        }

        draw_over(document, page_id, content)?;
    }

    Ok(())
}

/// An affine transform in PDF's order: `x' = a·x + c·y + e`, `y' = b·x + d·y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Affine([f64; 6]);

impl Affine {
    fn new(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> Self {
        Affine([a, b, c, d, e, f])
    }

    /// Applies `inner` first, then `self`.
    fn after(self, inner: Affine) -> Affine {
        let [a, b, c, d, e, f] = self.0;
        let [p, q, r, s, t, u] = inner.0;
        Affine::new(
            a * p + c * q,
            b * p + d * q,
            a * r + c * s,
            b * r + d * s,
            a * t + c * u + e,
            b * t + d * u + f,
        )
    }

    fn operands(self) -> String {
        self.0.map(|value| format!("{value:.4}")).join(" ")
    }
}

/// A page as pdf.js displays it: its visible box, turned by its `/Rotate`.
struct PageView {
    /// The displayed width and height, in points.
    width: f64,
    height: f64,
    /// From displayed points (origin top-left, y down) to the page's own coordinates.
    to_page: Affine,
}

impl PageView {
    fn of(document: &lopdf::Document, page_id: ObjectId) -> laravel::Result<Self> {
        let rect = inherited(document, page_id, b"CropBox")
            .or_else(|| inherited(document, page_id, b"MediaBox"))
            .and_then(|object| rectangle(document, object))
            .ok_or_else(|| laravel::Error::msg("A page has no size."))?;
        let rotate = inherited(document, page_id, b"Rotate")
            .and_then(|object| document.dereference(object).ok())
            .and_then(|(_, object)| object.as_i64().ok())
            .unwrap_or(0)
            .rem_euclid(360);

        let [x0, y0, x1, y1] = rect;
        let (w, h) = (x1 - x0, y1 - y0);

        Ok(match rotate {
            90 => PageView {
                width: h,
                height: w,
                to_page: Affine::new(0.0, 1.0, 1.0, 0.0, x0, y0),
            },
            180 => PageView {
                width: w,
                height: h,
                to_page: Affine::new(-1.0, 0.0, 0.0, 1.0, x1, y0),
            },
            270 => PageView {
                width: h,
                height: w,
                to_page: Affine::new(0.0, -1.0, -1.0, 0.0, x1, y1),
            },
            _ => PageView {
                width: w,
                height: h,
                to_page: Affine::new(1.0, 0.0, 0.0, -1.0, x0, y1),
            },
        })
    }

    fn box_size(&self, stamp: &Stamp) -> (f64, f64) {
        (stamp.width * self.width, stamp.height * self.height)
    }

    /// From the box's own coordinates (points, origin bottom-left, y up) to the page's.
    fn box_frame(&self, stamp: &Stamp) -> Affine {
        let (width, height) = self.box_size(stamp);
        let (left, top) = (stamp.x * self.width, stamp.y * self.height);

        let to_display = Affine::new(1.0, 0.0, 0.0, -1.0, left, top + height);

        // Turning clockwise on screen is turning by minus the angle once y points up.
        let radians = -stamp.rotation.to_radians();
        let (sin, cos) = radians.sin_cos();
        let (cx, cy) = (width / 2.0, height / 2.0);
        let turn = Affine::new(cos, sin, -sin, cos, cx - cos * cx + sin * cy, cy - sin * cx - cos * cy);

        self.to_page.after(to_display).after(turn)
    }
}

/// A page attribute, from the page or the nearest page-tree node above it that sets it.
fn inherited<'a>(document: &'a lopdf::Document, page_id: ObjectId, key: &[u8]) -> Option<&'a Object> {
    let mut node = document.get_dictionary(page_id).ok()?;

    for _ in 0..32 {
        if let Ok(value) = node.get(key) {
            return Some(value);
        }
        let parent = node.get(b"Parent").and_then(Object::as_reference).ok()?;
        node = document.get_dictionary(parent).ok()?;
    }

    None
}

fn rectangle(document: &lopdf::Document, object: &Object) -> Option<[f64; 4]> {
    let (_, object) = document.dereference(object).ok()?;
    let numbers: Vec<f64> = object
        .as_array()
        .ok()?
        .iter()
        .filter_map(|value| document.dereference(value).ok()?.1.as_float().ok().map(f64::from))
        .collect();
    let [ax, ay, bx, by] = numbers.as_slice() else {
        return None;
    };

    Some([ax.min(*bx), ay.min(*by), ax.max(*bx), ay.max(*by)])
}

/// Adds our content after the page's own, which is wrapped in `q … Q` so any state it leaves
/// behind, such as a changed coordinate system, can't move what we draw.
fn draw_over(document: &mut lopdf::Document, page_id: ObjectId, content: Vec<u8>) -> laravel::Result<()> {
    let existing: Vec<Object> = document
        .get_page_contents(page_id)
        .into_iter()
        .map(Object::Reference)
        .collect();

    let save = document.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
    let mut ours = b"\nQ\n".to_vec();
    ours.extend(content);
    let ours = document.add_object(Stream::new(Dictionary::new(), ours));

    let mut contents = vec![Object::Reference(save)];
    contents.extend(existing);
    contents.push(Object::Reference(ours));

    document
        .get_object_mut(page_id)
        .and_then(Object::as_dict_mut)
        .map_err(|error| laravel::Error::msg(format!("{error}")))?
        .set("Contents", contents);

    Ok(())
}

/// Sets `/Resources/<category>/<name>` on the page, keeping what it already has or inherits.
fn add_resource(
    document: &mut lopdf::Document,
    page_id: ObjectId,
    category: &str,
    name: &str,
    id: ObjectId,
) -> laravel::Result<()> {
    let pdf_error = |error: lopdf::Error| laravel::Error::msg(format!("{error}"));

    let resources = match document.get_or_create_resources(page_id).map_err(pdf_error)? {
        Object::Reference(id) => {
            let id = *id;
            document.get_object_mut(id).map_err(pdf_error)?
        }
        object => object,
    };
    let resources = resources.as_dict_mut().map_err(pdf_error)?;

    let category_object = match resources.get(category.as_bytes()) {
        Ok(Object::Reference(id)) => Some(*id),
        _ => None,
    };

    match category_object {
        Some(category_id) => {
            document
                .get_object_mut(category_id)
                .and_then(Object::as_dict_mut)
                .map_err(pdf_error)?
                .set(name, Object::Reference(id));
        }
        None => {
            if !resources.has(category.as_bytes()) {
                resources.set(category, Dictionary::new());
            }
            resources
                .get_mut(category.as_bytes())
                .and_then(Object::as_dict_mut)
                .map_err(pdf_error)?
                .set(name, Object::Reference(id));
        }
    }

    Ok(())
}

struct EmbeddedImage {
    id: ObjectId,
    width: f64,
    height: f64,
}

/// Adds the PNG as an image, its transparency kept as a soft mask so it doesn't cover the page.
fn embed_png(document: &mut lopdf::Document, png: &[u8]) -> laravel::Result<EmbeddedImage> {
    let image_error =
        |error: png::DecodingError| laravel::Error::msg(format!("The signature image is unreadable: {error}"));

    let mut decoder = png::Decoder::new(Cursor::new(png));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(image_error)?;
    // Checked on upload too; here it guards signatures saved before that check existed.
    if let Some(problem) = crate::sandbox::image_size_problem(reader.info().width, reader.info().height) {
        return Err(laravel::Error::msg(format!("The signature image {problem}.")));
    }
    let mut pixels = vec![0; reader.output_buffer_size().unwrap_or_default()];
    let info = reader.next_frame(&mut pixels).map_err(image_error)?;
    pixels.truncate(info.buffer_size());

    let (colour_channels, has_alpha, colour_space) = match info.color_type {
        png::ColorType::Grayscale => (1, false, "DeviceGray"),
        png::ColorType::GrayscaleAlpha => (1, true, "DeviceGray"),
        png::ColorType::Rgb => (3, false, "DeviceRGB"),
        png::ColorType::Rgba => (3, true, "DeviceRGB"),
        png::ColorType::Indexed => return Err(laravel::Error::msg("The signature image is unreadable.")),
    };
    let channels = colour_channels + usize::from(has_alpha);

    let mut colour = Vec::with_capacity(pixels.len());
    let mut alpha = Vec::new();
    for pixel in pixels.chunks_exact(channels) {
        colour.extend_from_slice(&pixel[..colour_channels]);
        if has_alpha {
            alpha.push(pixel[colour_channels]);
        }
    }

    let image = |colour_space: &str, bytes: &[u8]| -> laravel::Result<Stream> {
        Ok(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => info.width as i64,
                "Height" => info.height as i64,
                "ColorSpace" => colour_space,
                "BitsPerComponent" => 8,
                "Filter" => "FlateDecode",
            },
            deflate(bytes)?,
        ))
    };

    let mut stream = image(colour_space, &colour)?;
    if has_alpha {
        let mask = document.add_object(image("DeviceGray", &alpha)?);
        stream.dict.set("SMask", Object::Reference(mask));
    }

    Ok(EmbeddedImage {
        id: document.add_object(stream),
        width: f64::from(info.width),
        height: f64::from(info.height),
    })
}

fn deflate(bytes: &[u8]) -> laravel::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes)?;
    Ok(encoder.finish()?)
}

/// A PDF literal string in WinAnsi, which covers Latin-1 and typographic quotes and dashes;
/// other characters become `?`.
pub(crate) fn escape(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '(' | ')' | '\\' => format!("\\{character}"),
            ' '..='~' => character.to_string(),
            '\u{a0}'..='\u{ff}' => format!("\\{:03o}", character as u32),
            // WinAnsi puts these where Latin-1 has control characters.
            '‘' => "\\221".to_string(),
            '’' => "\\222".to_string(),
            '“' => "\\223".to_string(),
            '”' => "\\224".to_string(),
            '•' => "\\225".to_string(),
            '–' => "\\226".to_string(),
            '—' => "\\227".to_string(),
            '…' => "\\205".to_string(),
            _ => "?".to_string(),
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A one-page PDF of `width`×`height` points, turned by `rotate`, saying "Hello".
    pub(crate) fn blank_pdf(width: i64, height: i64, rotate: i64) -> Vec<u8> {
        let mut document = lopdf::Document::with_version("1.5");
        let pages_id = document.new_object_id();
        let content = document.add_object(Stream::new(
            Dictionary::new(),
            b"1 0 0 1 50 50 cm BT /F1 12 Tf (Hello) Tj ET".to_vec(),
        ));
        let page_id = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content,
            "Rotate" => rotate,
        });
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
                "MediaBox" => vec![0.into(), 0.into(), width.into(), height.into()],
            }),
        );
        let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        document.trailer.set("Root", catalog);

        let mut bytes = Vec::new();
        document.save_to(&mut bytes).unwrap();
        bytes
    }

    /// A 2×1 PNG: one opaque black pixel, one transparent one.
    pub(crate) fn tiny_png() -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0, 0, 0, 255, 0, 0, 0, 0]).unwrap();
        writer.finish().unwrap();
        bytes
    }

    fn point(affine: Affine, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = affine.0;
        ((a * x + c * y + e).round(), (b * x + d * y + f).round())
    }

    fn at(x: f64, y: f64, width: f64, height: f64) -> Stamp<'static> {
        Stamp {
            page: 1,
            x,
            y,
            width,
            height,
            rotation: 0.0,
            content: StampContent::Text(String::new()),
        }
    }

    #[test]
    fn boxes_are_measured_from_the_top_left_of_the_page_as_shown() {
        let pdf = lopdf::Document::load_mem(&blank_pdf(200, 100, 0)).unwrap();
        let page = pdf.get_pages()[&1];
        let view = PageView::of(&pdf, page).unwrap();
        let frame = view.box_frame(&at(0.5, 0.0, 0.25, 0.5));

        // The box's bottom-left and top-right corners, in page coordinates.
        assert_eq!(point(frame, 0.0, 0.0), (100.0, 50.0));
        assert_eq!(point(frame, 50.0, 50.0), (150.0, 100.0));
    }

    #[test]
    fn rotated_pages_are_measured_as_they_are_shown() {
        // Shown turned a quarter clockwise: 100 wide and 200 tall.
        let pdf = lopdf::Document::load_mem(&blank_pdf(200, 100, 90)).unwrap();
        let page = pdf.get_pages()[&1];
        let view = PageView::of(&pdf, page).unwrap();
        assert_eq!((view.width, view.height), (100.0, 200.0));

        // The shown top-left corner is the page's bottom-left.
        let frame = view.box_frame(&at(0.0, 0.0, 0.5, 0.25));
        assert_eq!(point(frame, 0.0, 50.0), (0.0, 0.0));
        // Across the shown page runs up the page.
        assert_eq!(point(frame, 50.0, 50.0), (0.0, 50.0));
    }

    #[test]
    fn stamps_draw_over_the_page_and_keep_it() {
        let png = tiny_png();
        let mut document = lopdf::Document::load_mem(&blank_pdf(200, 100, 0)).unwrap();
        stamp(
            &mut document,
            &[
                Stamp {
                    page: 1,
                    x: 0.1,
                    y: 0.1,
                    width: 0.3,
                    height: 0.3,
                    rotation: 0.0,
                    content: StampContent::Image(&png),
                },
                Stamp {
                    page: 1,
                    x: 0.5,
                    y: 0.5,
                    width: 0.4,
                    height: 0.2,
                    rotation: 0.0,
                    content: StampContent::Text("2026-12-08".into()),
                },
                // Pages that don't exist are ignored.
                Stamp {
                    page: 9,
                    x: 0.0,
                    y: 0.0,
                    width: 0.1,
                    height: 0.1,
                    rotation: 0.0,
                    content: StampContent::Image(&png),
                },
            ],
        )
        .unwrap();

        let page = document.get_pages()[&1];
        let content = String::from_utf8_lossy(&document.get_page_content(page)).into_owned();

        // The page's own content comes first, wrapped in `q … Q`, then the stamps.
        let own = content.find("(Hello) Tj ET").unwrap();
        let restored = content.find("\nQ\n").unwrap();
        assert!(content.starts_with("q\n") && own < restored, "{content:?}");
        assert!(restored < content.find("/PaperlessStamp0 Do").unwrap());
        assert!(content.contains("/PaperlessStamp0 Do"));
        assert!(content.contains("(2026-12-08) Tj"));

        let images = document.get_page_images(page).unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!((images[0].width, images[0].height), (2, 1));
    }

    #[test]
    fn text_is_escaped() {
        assert_eq!(escape("a (b) \\ é ✓"), "a \\(b\\) \\\\ \\351 ?");
    }
}
