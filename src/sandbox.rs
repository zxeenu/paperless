//! Parsing untrusted uploads in a separate, limited process. The queue worker never parses an
//! uploaded file itself: it runs this binary as `paperless sandbox:inspect <kind>`, which reads the
//! file on stdin, checks it, and answers on stdout. The child gets no environment (so no
//! secrets), a cap on memory, CPU time and open files, and is killed if it runs too long. Any
//! way it fails to answer counts as a damaged file, never as a good one.

use std::io::{Read, Write};
use std::process::{ExitCode, Stdio};
use std::time::Duration;

use laravel::config::Section;
use laravel::container::singleton;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

use crate::config::sandbox::Sandbox as SandboxConfig;
use crate::models::Document;

/// The child's subcommand. It runs before the app is configured.
pub const COMMAND: &str = "sandbox:inspect";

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

/// Runs the child's side when the binary was started as [`COMMAND`]; `None` otherwise. Called
/// from `main` before anything else.
pub fn run_child(args: &[String]) -> Option<ExitCode> {
    if args.get(1).map(String::as_str) != Some(COMMAND) {
        return None;
    }
    let Some(kind) = args.get(2).and_then(|name| Kind::from_name(name)) else {
        eprintln!("usage: {COMMAND} pdf|signature|logo < file");
        return Some(ExitCode::FAILURE);
    };

    let mut bytes = Vec::new();
    if std::io::stdin().read_to_end(&mut bytes).is_err() {
        return Some(ExitCode::FAILURE);
    }
    let answer = Answer {
        refusal: refusal(kind, &bytes),
    };
    let Ok(json) = serde_json::to_string(&answer) else {
        return Some(ExitCode::FAILURE);
    };
    if std::io::stdout().write_all(json.as_bytes()).is_err() {
        return Some(ExitCode::FAILURE);
    }

    Some(ExitCode::SUCCESS)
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
        let Mode::Process {
            binary,
            memory_bytes,
            time,
        } = &self.mode
        else {
            return Ok(refusal(kind, bytes));
        };

        let mut command = Command::new(binary);
        command
            .arg(COMMAND)
            .arg(kind.name())
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        limit(&mut command, *memory_bytes, time.as_secs().max(1));

        let mut child = command.spawn().map_err(|error| {
            laravel::Error::msg(format!(
                "Couldn't start the upload sandbox ({}): {error}",
                binary.display()
            ))
        })?;

        let mut stdin = child.stdin.take().expect("stdin is piped");
        let mut stdout = child.stdout.take().expect("stdout is piped");
        let input = bytes.to_vec();
        let run = async move {
            // A child that dies early closes its end; what it answered still counts.
            let writing = async move {
                let _ = stdin.write_all(&input).await;
                drop(stdin);
            };
            let mut answer = Vec::new();
            let mut limited = (&mut stdout).take(MAX_ANSWER_BYTES);
            let reading = limited.read_to_end(&mut answer);
            let (_, read) = tokio::join!(writing, reading);
            read.map(|_| answer)
        };

        let answer = match tokio::time::timeout(*time, run).await {
            Ok(Ok(answer)) => answer,
            Ok(Err(_)) | Err(_) => {
                let _ = child.kill().await;
                tracing::warn!(
                    kind = kind.name(),
                    "The upload sandbox gave no answer; refusing the file"
                );
                return Ok(Some(DAMAGED.to_string()));
            }
        };
        let status = tokio::time::timeout(*time, child.wait()).await;

        match (status, serde_json::from_slice::<Answer>(&answer)) {
            (Ok(Ok(status)), Ok(answer)) if status.success() => Ok(answer.refusal),
            (status, _) => {
                let _ = child.kill().await;
                tracing::warn!(
                    kind = kind.name(),
                    ?status,
                    "The upload sandbox failed; refusing the file"
                );
                Ok(Some(DAMAGED.to_string()))
            }
        }
    }
}

/// Caps the child's memory, CPU time, file writes and open files.
#[cfg(unix)]
fn limit(command: &mut Command, memory_bytes: u64, cpu_seconds: u64) {
    // SAFETY: the closure only calls setrlimit, which is async-signal-safe, between fork and
    // exec.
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

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![0; (width * height * 4) as usize])
            .unwrap();
        drop(writer);
        bytes
    }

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
