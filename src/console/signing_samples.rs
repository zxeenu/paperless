use laravel::console::{Console, command};
use laravel::storage;
use lopdf::{Object, Stream, dictionary};

use crate::signing::audit_trail::{Entry, Section, Trail};
use crate::signing::stamp::{Stamp, StampContent};
use crate::signing::{TrailPages, make_copy};

/// Where the samples go in the bucket, outside `documents/`, so nothing treats them as uploads.
const FOLDER: &str = "samples/signing";

/// Saves a sample signed page and audit trail, with names and reasons in Latin, Greek, Cyrillic
/// and Thaana, to the bucket under `samples/signing/`, to check how signed copies print. Made in
/// the sandbox and sealed if `SEAL_PROVIDER` is set, as signed copies are.
#[command("signing:samples")]
async fn signing_samples(
    /// Also write it to this file, to look at without the bucket.
    #[arg(long)]
    copy_to: Option<String>,
    /// Typeset the audit trail with Typst, once left to right and once right to left as for
    /// Dhivehi, instead of drawing it.
    #[arg(long)]
    typeset: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    if laravel::config().app.env.is_production() {
        console.error("`signing:samples` is for checking the PDF output outside production.");
        return Ok(1);
    }

    let names = [
        "ޢަލީ މުޙައްމަދު",
        "Αθηνά Ιβάνοβα",
        "Анна Петрова",
        "Zoë O'Connor",
        "ފާޠިމަތު ޒާހިރާ (HR)",
    ];
    let stamps: Vec<Stamp> = names
        .iter()
        .enumerate()
        .map(|(index, name)| Stamp {
            page: 1,
            x: 0.1,
            y: 0.12 + index as f64 * 0.1,
            width: 0.45,
            height: 0.05,
            rotation: 0.0,
            content: StampContent::Text((*name).to_string()),
        })
        .collect();

    let field = |label: &str, value: &str| Entry::Field {
        label: label.into(),
        value: value.into(),
        mono: false,
    };
    let trail = |language: &str, rtl: bool| {
        Trail {
        title: "Audit trail".into(),
        subtitle: "How “ކޮންޓްރެކްޓް 2026” was approved: a sample with names in several scripts. Times are UTC, with the organization's time (Indian/Maldives) beside them.".into(),
        sections: vec![
            Section {
                heading: "Workflow".into(),
                entries: vec![
                    field("Name", "ކޮންޓްރެކްޓް 2026"),
                    field("Organization", "Eggbase (eggbase.net)"),
                    Entry::PageCount {
                        label: "Pages".into(),
                        value: None,
                    },
                    Entry::Field {
                        label: "Approved".into(),
                        value: "2026-12-12 10:30:00 UTC · 2026-12-12 15:30:00 Indian/Maldives".into(),
                        mono: true,
                    },
                    Entry::Field {
                        label: "Workflow ID".into(),
                        value: "0193b5c2-7f1e-7a10-9c3d-5e6f7a8b9c0d".into(),
                        mono: true,
                    },
                ],
            },
            Section {
                heading: "Signatories".into(),
                entries: vec![
                    Entry::Subheading("Level 1: ފަރާތްތައް".into()),
                    field("Signed", "ޢަލީ މުޙައްމަދު <ali@eggbase.net>"),
                    field("Signed", "Αθηνά Ιβάνοβα <athina@eggbase.net>"),
                    field("Signed", "Анна Петрова <anna@eggbase.net>"),
                    field(
                        "Not drawn",
                        "李明 (Chinese isn't in the bundled fonts, so it prints as ?)",
                    ),
                ],
            },
            Section {
                heading: "Events".into(),
                entries: vec![
                    Entry::Event {
                        at: "2026-12-12 09:00:00 UTC".into(),
                        local: Some("2026-12-12 14:00:00 +05:00".into()),
                        title: "ފާޠިމަތު ޒާހިރާ rejected it".into(),
                        details: vec!["Reason: ޖުމްލަ ފައިސާގެ އަދަދު ރަނގަޅެއް ނޫން. ދެވަނަ ޞަފްޙާގެ ހަތަރުވަނަ ލައިން ބައްލަވާ.".into()],
                    },
                    Entry::Event {
                        at: "2026-12-12 10:30:00 UTC".into(),
                        local: Some("2026-12-12 15:30:00 +05:00".into()),
                        title: "ޢަލީ މުޙައްމަދު approved and signed".into(),
                        details: vec!["Level 1 · Signature 3f7a9c…".into()],
                    },
                ],
            },
        ],
        footer: "Paperless · sample · ކޮންޓްރެކްޓް 2026".into(),
        language: language.into(),
        rtl,
    }
    };
    let pages = if typeset {
        TrailPages::Typeset(vec![trail("en", false), trail("dv", true)])
    } else {
        TrailPages::Drawn(trail("en", false))
    };

    let mut blank = Vec::new();
    blank_page()
        .save_to(&mut blank)
        .map_err(|error| laravel::Error::msg(format!("{error}")))?;
    let (bytes, signer) = make_copy(&blank, &[], &stamps, &pages).await?;
    let key = format!("{FOLDER}/{}-scripts.pdf", laravel::now().strftime("%Y%m%d-%H%M%S"));
    if let Some(path) = &copy_to {
        std::fs::write(path, &bytes)?;
    }
    storage::put(&key, bytes).await?;

    console.success(format!("Saved {key} in the bucket."));
    match signer {
        Some(signer) => console.info(format!("Sealed by {}.", signer.name)),
        None => console.info("Not sealed: SEAL_PROVIDER is off."),
    }

    Ok(0)
}

/// An A4 page with a faint frame, to stamp on.
fn blank_page() -> lopdf::Document {
    let mut document = lopdf::Document::with_version("1.7");
    let pages_id = document.new_object_id();
    let content = document.add_object(Stream::new(
        lopdf::Dictionary::new(),
        b"0.85 G 1 w 30 30 535 782 re S".to_vec(),
    ));
    let page = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        "Contents" => content,
        "Resources" => dictionary! {},
    });
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![Object::Reference(page)],
            "Count" => 1,
        }),
    );
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    document.trailer.set("Root", catalog);

    document
}
