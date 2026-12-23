//! The sandbox with its real child process: this package's own binary, which cargo builds
//! for these tests.

use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use app::active_content;
use app::sandbox::{CheckedDocument, DAMAGED, Inspector, Kind};
use app::signing::TrailPages;
use app::signing::audit_trail::{Entry, Section, Trail};
use app::signing::fonts;
use app::signing::stamp::{Stamp, StampContent};
use app::testing::{pdf, pdf_with_active_content, png};
use laravel::testing::prelude::*;

const MB: u64 = 1024 * 1024;

fn sandbox() -> Inspector {
    Inspector::process(env!("CARGO_BIN_EXE_paperless"), 512 * MB, Duration::from_secs(20))
}

/// A PNG whose header claims `width` × `height`, with a valid checksum, but no such pixels.
fn claimed(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = png(1, 1);
    bytes[16..20].copy_from_slice(&width.to_be_bytes());
    bytes[20..24].copy_from_slice(&height.to_be_bytes());
    let mut crc = flate2::Crc::new();
    crc.update(&bytes[12..29]);
    bytes[29..33].copy_from_slice(&crc.sum().to_be_bytes());
    bytes
}

/// A program standing in for the child, from a shell script.
fn stand_in(name: &str, script: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("paperless-sandbox-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[laravel::test]
async fn the_child_checks_each_kind_of_file(_app: Application) -> laravel::Result<()> {
    let sandbox = sandbox();

    assert_eq!(sandbox.inspect(Kind::Pdf, &pdf()).await?, None);
    assert_eq!(
        sandbox.inspect(Kind::Pdf, b"hello").await?.as_deref(),
        Some("isn't a PDF")
    );

    assert_eq!(sandbox.inspect(Kind::Signature, &png(600, 200)).await?, None);
    let refused = sandbox.inspect(Kind::Signature, &claimed(30_000, 30_000)).await?;
    assert!(refused.is_some_and(|reason| reason.contains("30000 × 30000")));

    assert_eq!(sandbox.inspect(Kind::Logo, &png(300, 100)).await?, None);
    assert!(sandbox.inspect(Kind::Logo, b"GIF89a broken").await?.is_some());
    let refused = sandbox.inspect(Kind::Logo, &claimed(30_000, 30_000)).await?;
    assert!(refused.is_some_and(|reason| reason.contains("4000 pixels")));

    Ok(())
}

#[laravel::test]
async fn one_child_checks_a_document_and_strips_its_active_content(_app: Application) -> laravel::Result<()> {
    let checked = |document: Vec<u8>| async move { sandbox().check_document(&document).await };

    let CheckedDocument::Cleaned(cleaned) = checked(pdf_with_active_content()).await? else {
        panic!("a PDF with active content passes, cleaned");
    };
    assert_eq!(cleaned.removed.len(), 4);
    let saved = lopdf::Document::load_mem(&cleaned.pdf).expect("the cleaned copy opens");
    assert!(active_content::find(&saved).is_empty());
    assert!(matches!(checked(pdf()).await?, CheckedDocument::Cleaned(cleaned) if cleaned.removed.is_empty()));

    // What isn't a PDF is refused before anything is cleaned.
    assert!(matches!(checked(b"hello".to_vec()).await?, CheckedDocument::Refused(_)));

    // A refusal no real check would give, too long to pass on to the uploader, is refused as damaged.
    let rambling = Inspector::process(
        stand_in(
            "rambling",
            r#"cat >/dev/null; printf '{"refusal":"%05000d","error":null,"removed":[]}\n' 0"#,
        ),
        512 * MB,
        Duration::from_secs(1),
    );
    assert!(matches!(
        rambling.check_document(&pdf()).await?,
        CheckedDocument::Refused(reason) if reason == DAMAGED
    ));

    // A child that gives no answer refuses the file, never keeps it as it was.
    let silent = Inspector::process(stand_in("silent", "exit 0"), 512 * MB, Duration::from_secs(1));
    assert!(matches!(
        silent.check_document(&pdf_with_active_content()).await?,
        CheckedDocument::Refused(reason) if reason == DAMAGED
    ));

    Ok(())
}

#[laravel::test]
async fn a_child_that_hangs_crashes_or_talks_nonsense_refuses_the_file(_app: Application) -> laravel::Result<()> {
    let limited =
        |script: &str, name: &str| Inspector::process(stand_in(name, script), 512 * MB, Duration::from_secs(1));

    let started = std::time::Instant::now();
    let hangs = limited("sleep 30", "hangs").inspect(Kind::Pdf, &pdf()).await?;
    assert_eq!(hangs.as_deref(), Some(DAMAGED));
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "it was killed, not waited for"
    );

    let crashes = limited("kill -SEGV $$", "crashes").inspect(Kind::Pdf, &pdf()).await?;
    assert_eq!(crashes.as_deref(), Some(DAMAGED));

    let nonsense = limited("echo 'all good'", "nonsense")
        .inspect(Kind::Pdf, &pdf())
        .await?;
    assert_eq!(nonsense.as_deref(), Some(DAMAGED));

    // A clean-looking answer with a failing exit doesn't count either.
    let failing = limited("echo '{\"refusal\":null}'; exit 3", "failing")
        .inspect(Kind::Pdf, &pdf())
        .await?;
    assert_eq!(failing.as_deref(), Some(DAMAGED));

    Ok(())
}

#[laravel::test]
async fn a_sandbox_that_cant_start_is_an_error_to_retry(_app: Application) -> laravel::Result<()> {
    let missing = Inspector::process("/nonexistent/paperless", 512 * MB, Duration::from_secs(1));

    assert!(missing.inspect(Kind::Pdf, &pdf()).await.is_err());

    Ok(())
}

#[laravel::test]
async fn the_child_gets_no_environment(_app: Application) -> laravel::Result<()> {
    // Prints a refusal only if it can see a variable the parent has.
    // SAFETY: set before any child starts, and read only by it.
    unsafe { std::env::set_var("PAPERLESS_SANDBOX_SECRET", "leaked") };
    let snoop = stand_in(
        "snoop",
        r#"if [ -n "$PAPERLESS_SANDBOX_SECRET" ]; then echo '{"refusal":"saw a secret"}'; else echo '{"refusal":null}'; fi"#,
    );

    let answer = Inspector::process(snoop, 512 * MB, Duration::from_secs(5))
        .inspect(Kind::Pdf, &pdf())
        .await?;
    assert_eq!(answer, None);

    Ok(())
}

#[laravel::test]
async fn the_child_runs_within_its_limits(_app: Application) -> laravel::Result<()> {
    // Answers with its own limits: memory in KiB, CPU seconds, file size and open files.
    let reporter = stand_in(
        "limits",
        r#"echo "{\"refusal\":\"$(ulimit -v) $(ulimit -t) $(ulimit -f) $(ulimit -n)\"}""#,
    );

    let limits = Inspector::process(reporter, 512 * MB, Duration::from_secs(7))
        .inspect(Kind::Pdf, &pdf())
        .await?;
    assert_eq!(limits.as_deref(), Some("524288 7 0 16"));

    Ok(())
}

fn trail_in(language: &str, rtl: bool) -> Trail {
    Trail {
        title: "Audit trail".into(),
        subtitle: "How it was approved.".into(),
        sections: vec![Section {
            heading: "Original document".into(),
            entries: vec![
                Entry::PageCount {
                    label: "Pages".into(),
                    value: None,
                },
                Entry::Field {
                    label: "Signed".into(),
                    value: "ޢަލީ <ali@example.com>".into(),
                    mono: false,
                },
            ],
        }],
        footer: "Paperless".into(),
        language: language.into(),
        rtl,
    }
}

fn trail() -> TrailPages {
    TrailPages::Drawn(trail_in("en", false))
}

fn at(page: u32, content: StampContent) -> Stamp {
    Stamp {
        page,
        x: 0.1,
        y: 0.1,
        width: 0.3,
        height: 0.2,
        rotation: 0.0,
        content,
    }
}

#[laravel::test]
async fn the_child_typesets_the_trail_within_the_least_memory_it_gets(_app: Application) -> laravel::Result<()> {
    let sandbox = Inspector::process(env!("CARGO_BIN_EXE_paperless"), 256 * MB, Duration::from_secs(20));
    let pages = TrailPages::Typeset(vec![trail_in("en", false), trail_in("dv", true)]);

    let signed = sandbox.sign(&pdf(), &[], &[], &pages, None).await?;

    let document = lopdf::Document::load_mem(&signed).unwrap();
    assert_eq!(document.get_pages().len(), 3, "the page, then a trail in each language");
    assert!(
        document
            .extract_text(&[2])
            .unwrap()
            .contains("1, followed by this audit trail")
    );

    Ok(())
}

#[laravel::test]
async fn the_child_makes_the_signed_copy(_app: Application) -> laravel::Result<()> {
    let stamps = [
        at(1, StampContent::Image(0)),
        at(1, StampContent::Text("2026-12-12".into())),
    ];

    let signed = sandbox()
        .sign(&pdf(), &[png(600, 200)], &stamps, &trail(), None)
        .await?;

    let document = lopdf::Document::load_mem(&signed).unwrap();
    let pages = document.get_pages();
    assert_eq!(pages.len(), 2, "the page, then the trail");
    assert_eq!(document.get_page_images(pages[&1]).unwrap().len(), 1);
    assert!(fonts::page_text(&document, pages[&1]).contains("2026-12-12\n"));
    let trail = fonts::page_text(&document, pages[&2]);
    assert!(trail.contains("1, followed by this audit trail\n"), "{trail}");
    assert!(trail.contains("<ali@example.com>"), "{trail}");

    Ok(())
}

#[laravel::test]
async fn what_the_child_cant_sign_is_an_error(_app: Application) -> laravel::Result<()> {
    let sandbox = sandbox();

    assert!(sandbox.sign(b"hello", &[], &[], &trail(), None).await.is_err());
    let unreadable = sandbox
        .sign(
            &pdf(),
            &[b"not a png".to_vec()],
            &[at(1, StampContent::Image(0))],
            &trail(),
            None,
        )
        .await
        .unwrap_err();
    assert!(
        unreadable.to_string().contains("signature image is unreadable"),
        "{unreadable}"
    );
    let missing = sandbox
        .sign(&pdf(), &[], &[at(1, StampContent::Image(0))], &trail(), None)
        .await;
    assert!(missing.is_err());

    Ok(())
}

#[laravel::test]
async fn a_signing_child_that_hangs_or_crashes_is_an_error(_app: Application) -> laravel::Result<()> {
    let limited =
        |script: &str, name: &str| Inspector::process(stand_in(name, script), 512 * MB, Duration::from_secs(1));

    let started = std::time::Instant::now();
    assert!(
        limited("sleep 30", "signing-hangs")
            .sign(&pdf(), &[], &[], &trail(), None)
            .await
            .is_err()
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "it was killed, not waited for"
    );

    assert!(
        limited("kill -SEGV $$", "signing-crashes")
            .sign(&pdf(), &[], &[], &trail(), None)
            .await
            .is_err()
    );
    // A signed copy with a failing exit doesn't count.
    assert!(
        limited("printf '{\"error\":null}\\n%%PDF-1.7'; exit 3", "signing-fails")
            .sign(&pdf(), &[], &[], &trail(), None)
            .await
            .is_err()
    );

    Ok(())
}
