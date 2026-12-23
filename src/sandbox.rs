//! Parsing untrusted files in a separate, limited process. The queue worker never parses an
//! uploaded file itself: it runs this binary as `paperless sandbox:inspect <kind>`, which reads the
//! file on stdin, checks it, and answers on stdout, as `paperless sandbox:document` to check an
//! uploaded PDF and strip its active content in one go, and as `paperless sandbox:sign` to make a signed copy from the original PDF and
//! the signature images. The child gets no environment (so
//! no secrets), a cap on memory, CPU time and open files, and is killed if it runs too long. Any
//! way it fails to answer counts as a damaged file, never as a good one, and as a failed signing.

use std::io::{Read, Write};
use std::process::{ExitCode, Stdio};
use std::time::Duration;

use laravel::config::Section;
use laravel::container::singleton;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

use crate::active_content::{self, Cleaned, Removed};
use crate::config::sandbox::Sandbox as SandboxConfig;
use crate::models::Document;
use crate::seal::Slot;
use crate::signing::{self, TrailPages, stamp::Stamp};

/// The child's subcommands. They run before the app is configured.
pub const COMMAND: &str = "sandbox:inspect";
pub const SIGN_COMMAND: &str = "sandbox:sign";
pub const DOCUMENT_COMMAND: &str = "sandbox:document";

/// What a file that couldn't be checked is refused as.
pub const DAMAGED: &str = "is damaged and can't be opened";

/// The widest or tallest a signature or logo may be, and the most pixels it may have: plenty
/// for either, and small enough that decoding it can't exhaust memory.
pub const MAX_IMAGE_SIDE: u32 = 4000;
pub const MAX_IMAGE_PIXELS: u64 = 4_000_000;

/// The least memory the child is given, whatever `UPLOAD_SANDBOX_MEMORY_MB` says.
const MIN_MEMORY_MB: u64 = 256;

/// The longest answer read from the child; a real one is a short line.
const MAX_ANSWER_BYTES: u64 = 4096;

/// How much bigger than what it was sent a signed copy may be: stamps and trail pages add far
/// less, and rewriting can't double a PDF.
const MAX_SIGNED_GROWTH_BYTES: u64 = 16 * 1024 * 1024;

/// What kind of file to check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pdf,
    Signature,
    Logo,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Pdf => "pdf",
            Kind::Signature => "signature",
            Kind::Logo => "logo",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        match name {
            "pdf" => Some(Kind::Pdf),
            "signature" => Some(Kind::Signature),
            "logo" => Some(Kind::Logo),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Answer {
    refusal: Option<String>,
}

/// What `sandbox:sign` is sent: this as JSON after its length (4 bytes, little-endian), then the
/// PDF and each image, of the lengths given.
#[derive(Serialize)]
struct SigningRequest<'a> {
    stamps: &'a [Stamp],
    trail: &'a TrailPages,
    slot: Option<&'a Slot>,
    pdf_length: usize,
    image_lengths: Vec<usize>,
}

#[derive(Deserialize)]
struct ReceivedSigning {
    stamps: Vec<Stamp>,
    trail: TrailPages,
    slot: Option<Slot>,
    pdf_length: usize,
    image_lengths: Vec<usize>,
}

/// What `sandbox:document` answers: this as one line of JSON, then the cleaned PDF when it was
/// neither refused nor failed to clean.
#[derive(Serialize, Deserialize)]
struct DocumentAnswer {
    refusal: Option<String>,
    error: Option<String>,
    removed: Vec<Removed>,
}

/// An uploaded document after [`Inspector::check_document`].
pub enum CheckedDocument {
    /// Why it can't be a document.
    Refused(String),
    /// It can, and this is it without its active content.
    Cleaned(Cleaned),
}

/// What `sandbox:sign` answers: this as one line of JSON, then the signed PDF when there's no
/// error.
#[derive(Serialize, Deserialize)]
struct SigningAnswer {
    error: Option<String>,
}

/// Why `bytes` can't be taken as a file of `kind`, if they can't. The checks themselves; run
/// them through [`Inspector::inspect`], never directly on an upload.
pub fn refusal(kind: Kind, bytes: &[u8]) -> Option<String> {
    match kind {
        Kind::Pdf => Document::pdf_refusal(bytes).map(str::to_string),
        Kind::Signature => signature_refusal(bytes),
        Kind::Logo => logo_refusal(bytes),
    }
}

/// A signature must be a PNG that decodes, within [`MAX_IMAGE_SIDE`] and [`MAX_IMAGE_PIXELS`],
/// checked before its pixels are allocated.
fn signature_refusal(bytes: &[u8]) -> Option<String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let Ok(mut reader) = decoder.read_info() else {
        return Some("isn't a readable PNG".to_string());
    };
    let (width, height) = (reader.info().width, reader.info().height);
    if let Some(problem) = image_size_problem(width, height) {
        return Some(problem);
    }

    let mut pixels = vec![0; reader.output_buffer_size().unwrap_or_default()];
    match reader.next_frame(&mut pixels) {
        Ok(_) => None,
        Err(_) => Some("isn't a readable PNG".to_string()),
    }
}

/// A logo must be a PNG, JPEG, GIF, WebP or BMP that decodes, within [`MAX_IMAGE_SIDE`] and
/// [`MAX_IMAGE_PIXELS`], checked before its pixels are allocated.
fn logo_refusal(bytes: &[u8]) -> Option<String> {
    const UNREADABLE: &str = "isn't a readable PNG, JPEG, GIF, WebP or BMP image";
    let reader = || {
        image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .ok()
    };

    // Reading the dimensions only parses the header; the pixels are decoded after the check.
    let Some((width, height)) = reader().and_then(|reader| reader.into_dimensions().ok()) else {
        return Some(UNREADABLE.to_string());
    };
    if let Some(problem) = image_size_problem(width, height) {
        return Some(problem);
    }

    let Some(mut reader) = reader() else {
        return Some(UNREADABLE.to_string());
    };
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_SIDE);
    limits.max_image_height = Some(MAX_IMAGE_SIDE);
    limits.max_alloc = Some(MAX_IMAGE_PIXELS * 8);
    reader.limits(limits);
    match reader.decode() {
        Ok(_) => None,
        Err(_) => Some(UNREADABLE.to_string()),
    }
}

/// Why an image of `width` × `height` pixels is too big, if it is.
pub fn image_size_problem(width: u32, height: u32) -> Option<String> {
    (width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE || u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS).then(
        || {
            format!(
                "is {width} × {height} pixels; it must be at most {MAX_IMAGE_SIDE} pixels wide or tall and {} megapixels in all",
                MAX_IMAGE_PIXELS / 1_000_000
            )
        },
    )
}

/// Runs the child's side when the binary was started as [`COMMAND`] or [`SIGN_COMMAND`];
/// `None` otherwise. Called from `main` before anything else.
pub fn run_child(args: &[String]) -> Option<ExitCode> {
    let answer: fn(&[String], &[u8]) -> Option<Vec<u8>> = match args.get(1).map(String::as_str) {
        Some(COMMAND) => inspect_answer,
        Some(SIGN_COMMAND) => sign_answer,
        Some(DOCUMENT_COMMAND) => document_answer,
        _ => return None,
    };

    let mut bytes = Vec::new();
    if std::io::stdin().read_to_end(&mut bytes).is_err() {
        return Some(ExitCode::FAILURE);
    }
    let Some(answer) = answer(args, &bytes) else {
        return Some(ExitCode::FAILURE);
    };
    if std::io::stdout().write_all(&answer).is_err() {
        return Some(ExitCode::FAILURE);
    }

    Some(ExitCode::SUCCESS)
}

fn inspect_answer(args: &[String], bytes: &[u8]) -> Option<Vec<u8>> {
    let Some(kind) = args.get(2).and_then(|name| Kind::from_name(name)) else {
        eprintln!("usage: {COMMAND} pdf|signature|logo < file");
        return None;
    };
    serde_json::to_vec(&Answer {
        refusal: refusal(kind, bytes),
    })
    .ok()
}

fn document_answer(_args: &[String], bytes: &[u8]) -> Option<Vec<u8>> {
    let answer = |refusal, error, removed| DocumentAnswer {
        refusal,
        error,
        removed,
    };
    if let Some(refusal) = refusal(Kind::Pdf, bytes) {
        return framed(&answer(Some(refusal), None, Vec::new()), Vec::new());
    }
    match active_content::clean(bytes) {
        Ok(cleaned) => framed(&answer(None, None, cleaned.removed), cleaned.pdf),
        Err(error) => framed(&answer(None, Some(error.to_string()), Vec::new()), Vec::new()),
    }
}

fn sign_answer(_args: &[String], bytes: &[u8]) -> Option<Vec<u8>> {
    let header_length = usize::try_from(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?)).ok()?;
    let header_end = 4usize.checked_add(header_length)?;
    let request: ReceivedSigning = serde_json::from_slice(bytes.get(4..header_end)?).ok()?;

    let mut rest = bytes.get(header_end..)?;
    let mut take = |length: usize| {
        let (taken, left) = rest.split_at_checked(length)?;
        rest = left;
        Some(taken)
    };
    let pdf = take(request.pdf_length)?;
    let images = request
        .image_lengths
        .iter()
        .map(|length| take(*length).map(<[u8]>::to_vec))
        .collect::<Option<Vec<_>>>()?;

    let (error, signed) = match signing::render(pdf, &images, &request.stamps, &request.trail, request.slot.as_ref()) {
        Ok(signed) => (None, signed),
        Err(error) => (Some(error.to_string()), Vec::new()),
    };
    framed(&SigningAnswer { error }, signed)
}

/// A JSON header line followed by the bytes it describes, as the child answers.
fn framed(header: &impl Serialize, body: Vec<u8>) -> Option<Vec<u8>> {
    let mut answer = serde_json::to_vec(header).ok()?;
    answer.push(b'\n');
    answer.extend(body);
    Some(answer)
}

/// The child's answer split into its JSON header line and the bytes after it.
fn split_answer<T: serde::de::DeserializeOwned>(mut answer: Vec<u8>) -> Option<(T, Vec<u8>)> {
    let split = answer.iter().position(|byte| *byte == b'\n')?;
    let body = answer.split_off(split + 1);
    let header = serde_json::from_slice(&answer[..split]).ok()?;
    Some((header, body))
}

/// Checks uploaded files, in a limited child process or, for the tests, in place.
pub struct Inspector {
    mode: Mode,
}

enum Mode {
    Process {
        binary: std::path::PathBuf,
        memory_bytes: u64,
        time: Duration,
    },
    InPlace,
}

#[singleton]
async fn inspector(config: Section<SandboxConfig>) -> laravel::Result<Inspector> {
    if config.mode.trim() == "off" {
        return Ok(Inspector::in_place());
    }

    // The binary itself needs over 64 MB to start; below this every file would be refused.
    let memory_mb = config.memory_mb.max(MIN_MEMORY_MB);
    Ok(Inspector::process(
        // The sandbox child is this same binary; whoever can replace it already runs code here.
        // nosemgrep: rust.lang.security.current-exe.current-exe
        std::env::current_exe()?,
        memory_mb * 1024 * 1024,
        Duration::from_secs(config.seconds),
    ))
}

impl Inspector {
    /// Runs `binary sandbox:inspect` for each check, within the given memory and time.
    pub fn process(binary: impl Into<std::path::PathBuf>, memory_bytes: u64, time: Duration) -> Self {
        Self {
            mode: Mode::Process {
                binary: binary.into(),
                memory_bytes,
                time,
            },
        }
    }

    /// Checks in the calling process, unprotected; only for the tests.
    pub fn in_place() -> Self {
        Self { mode: Mode::InPlace }
    }

    /// Why `bytes` can't be taken as a file of `kind`, if they can't. A child that's killed,
    /// runs out of time or crashes refuses the file as [`DAMAGED`]; one that can't be started is
    /// an error, so the job is retried.
    pub async fn inspect(&self, kind: Kind, bytes: &[u8]) -> laravel::Result<Option<String>> {
        if matches!(self.mode, Mode::InPlace) {
            return Ok(refusal(kind, bytes));
        }

        let answer = self
            .run(&[COMMAND, kind.name()], bytes, MAX_ANSWER_BYTES)
            .await?
            .and_then(|answer| serde_json::from_slice::<Answer>(&answer).ok());
        match answer {
            Some(answer) => Ok(answer.refusal),
            None => {
                tracing::warn!(kind = kind.name(), "The upload sandbox failed; refusing the file");
                Ok(Some(DAMAGED.to_string()))
            }
        }
    }

    /// The signed copy of `pdf` (see [`signing::render`]), made in the child. Its error, or a
    /// child that's killed, runs out of time or crashes, is an error, so the signing is tried
    /// again and, in the end, recorded as failed.
    pub async fn sign(
        &self,
        pdf: &[u8],
        images: &[Vec<u8>],
        stamps: &[Stamp],
        trail: &TrailPages,
        slot: Option<&Slot>,
    ) -> laravel::Result<Vec<u8>> {
        if matches!(self.mode, Mode::InPlace) {
            return signing::render(pdf, images, stamps, trail, slot);
        }

        let header = serde_json::to_vec(&SigningRequest {
            stamps,
            trail,
            slot,
            pdf_length: pdf.len(),
            image_lengths: images.iter().map(Vec::len).collect(),
        })?;
        let header_length = u32::try_from(header.len())
            .map_err(|_| laravel::Error::msg("The signing request is too large for the sandbox."))?;
        let mut input = Vec::with_capacity(4 + header.len() + pdf.len() + images.iter().map(Vec::len).sum::<usize>());
        input.extend(header_length.to_le_bytes());
        input.extend(header);
        input.extend_from_slice(pdf);
        for image in images {
            input.extend_from_slice(image);
        }
        let most = 2 * input.len() as u64 + MAX_SIGNED_GROWTH_BYTES;

        let failed = || {
            laravel::Error::msg(
                "The signing sandbox gave no answer: the PDF or a signature image may be damaged, or too large to sign within its limits.",
            )
        };
        let answer = self.run(&[SIGN_COMMAND], &input, most).await?.ok_or_else(failed)?;
        let (header, signed) = split_answer::<SigningAnswer>(answer).ok_or_else(failed)?;
        match header.error {
            Some(error) => Err(laravel::Error::msg(error)),
            None => Ok(signed),
        }
    }

    /// Checks an uploaded document the way [`inspect`](Self::inspect) checks a PDF and, if it
    /// passes, strips its active content (see [`active_content::clean`]), in one child that
    /// parses it once and has twice the time. A child that's killed, runs out of time or crashes
    /// refuses it as [`DAMAGED`], so it's never kept with its active content; one that can't be
    /// started, or a PDF that passed but couldn't be cleaned, is an error, so the job is retried.
    pub async fn check_document(&self, pdf: &[u8]) -> laravel::Result<CheckedDocument> {
        if matches!(self.mode, Mode::InPlace) {
            return Ok(match refusal(Kind::Pdf, pdf) {
                Some(reason) => CheckedDocument::Refused(reason),
                None => CheckedDocument::Cleaned(active_content::clean(pdf)?),
            });
        }

        let most = 2 * pdf.len() as u64 + MAX_SIGNED_GROWTH_BYTES;
        let answer = self
            .run_for(&[DOCUMENT_COMMAND], pdf, most, 2)
            .await?
            .and_then(split_answer::<DocumentAnswer>);
        let Some((header, cleaned)) = answer else {
            tracing::warn!("The upload sandbox failed on a document; refusing it");
            return Ok(CheckedDocument::Refused(DAMAGED.to_string()));
        };

        match (header.refusal, header.error) {
            // A real reason is a short line; a longer one means the child was taken over.
            (Some(reason), _) if reason.len() as u64 > MAX_ANSWER_BYTES => {
                tracing::warn!("The upload sandbox answered with an overlong refusal; refusing the file");
                Ok(CheckedDocument::Refused(DAMAGED.to_string()))
            }
            (Some(reason), _) => Ok(CheckedDocument::Refused(reason)),
            (None, Some(error)) => Err(laravel::Error::msg(error)),
            (None, None) => Ok(CheckedDocument::Cleaned(Cleaned {
                pdf: cleaned,
                removed: header.removed,
            })),
        }
    }

    async fn run(&self, args: &[&str], input: &[u8], most: u64) -> laravel::Result<Option<Vec<u8>>> {
        self.run_for(args, input, most, 1).await
    }

    /// Runs the child with `args`, sends it `input` and returns what it answered, up to
    /// `most` bytes, giving it `turns` times the configured time. `None` when it's killed, runs
    /// out of time, crashes or exits with a failure; an error when it can't be started.
    async fn run_for(&self, args: &[&str], input: &[u8], most: u64, turns: u32) -> laravel::Result<Option<Vec<u8>>> {
        let Mode::Process {
            binary,
            memory_bytes,
            time,
        } = &self.mode
        else {
            return Ok(None);
        };

        let mut command = Command::new(binary);
        command
            .args(args)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let time = *time * turns;
        limit(&mut command, *memory_bytes, time.as_secs().max(1));

        let mut child = command.spawn().map_err(|error| {
            laravel::Error::msg(format!("Couldn't start the sandbox ({}): {error}", binary.display()))
        })?;

        let mut stdin = child.stdin.take().expect("stdin is piped");
        let mut stdout = child.stdout.take().expect("stdout is piped");
        let run = async move {
            // A child that dies early closes its end; what it answered still counts.
            let writing = async move {
                let _ = stdin.write_all(input).await;
                drop(stdin);
            };
            let mut answer = Vec::new();
            let mut limited = (&mut stdout).take(most);
            let reading = limited.read_to_end(&mut answer);
            let (_, read) = tokio::join!(writing, reading);
            read.map(|_| answer)
        };

        let answer = match tokio::time::timeout(time, run).await {
            Ok(Ok(answer)) => answer,
            Ok(Err(_)) | Err(_) => {
                let _ = child.kill().await;
                tracing::warn!(command = args[0], "The sandbox gave no answer in time");
                return Ok(None);
            }
        };

        match tokio::time::timeout(time, child.wait()).await {
            Ok(Ok(status)) if status.success() => Ok(Some(answer)),
            status => {
                let _ = child.kill().await;
                tracing::warn!(command = args[0], ?status, "The sandbox failed");
                Ok(None)
            }
        }
    }
}

/// Caps the child's memory, CPU time, file writes and open files.
#[cfg(unix)]
fn limit(command: &mut Command, memory_bytes: u64, cpu_seconds: u64) {
    // SAFETY: the closure only calls setrlimit, which is async-signal-safe, between fork and
    // exec. `pre_exec` is unsafe by signature; there's no safe way to set a child's limits.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe {
        command.pre_exec(move || {
            let set = |resource, value: u64| {
                let limit = libc::rlimit {
                    rlim_cur: value as libc::rlim_t,
                    rlim_max: value as libc::rlim_t,
                };
                if libc::setrlimit(resource, &limit) == 0 {
                    Ok(())
                } else {
                    Err(std::io::Error::last_os_error())
                }
            };
            set(libc::RLIMIT_AS, memory_bytes)?;
            set(libc::RLIMIT_CPU, cpu_seconds)?;
            set(libc::RLIMIT_FSIZE, 0)?;
            set(libc::RLIMIT_NOFILE, 16)?;
            Ok(())
        });
    }
}

#[cfg(not(unix))]
fn limit(_command: &mut Command, _memory_bytes: u64, _cpu_seconds: u64) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::png;

    /// A PNG whose header claims `width` × `height` but carries no pixels.
    fn claimed(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = png(1, 1);
        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        bytes[20..24].copy_from_slice(&height.to_be_bytes());
        let mut crc = flate2::Crc::new();
        crc.update(&bytes[12..29]);
        bytes[29..33].copy_from_slice(&crc.sum().to_be_bytes());
        bytes
    }

    #[test]
    fn signatures_must_be_readable_pngs_of_a_sensible_size() {
        assert_eq!(refusal(Kind::Signature, &png(600, 200)), None);
        assert!(refusal(Kind::Signature, b"not a png").is_some());
        assert!(
            refusal(Kind::Signature, &claimed(30_000, 30_000)).is_some_and(|reason| reason.contains("30000 × 30000"))
        );
        assert!(refusal(Kind::Signature, &claimed(4000, 4000)).is_some_and(|reason| reason.contains("4000 × 4000")));
        assert!(image_size_problem(4000, 1000).is_none());
        assert!(image_size_problem(4001, 10).is_some());
    }

    #[test]
    fn logos_must_be_readable_images_of_a_sensible_size() {
        assert_eq!(refusal(Kind::Logo, &png(300, 100)), None);
        assert!(refusal(Kind::Logo, b"GIF89a broken").is_some());
        assert!(refusal(Kind::Logo, br#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#).is_some());
        assert!(refusal(Kind::Logo, &claimed(30_000, 30_000)).is_some_and(|reason| reason.contains("4000 pixels")));
    }
}
