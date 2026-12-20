//! Copies the app's log files (the `daily` channel's) to object storage under `logs/`, so they
//! outlast the server, and they reach the nightly backup with the rest of the bucket.

use std::path::{Path, PathBuf};

use laravel::config::filesystems::LocalDisk;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::time::civil;

use crate::config::log_drain::LogDrain;

/// Where log files go in the bucket.
const PREFIX: &str = "logs";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Drained {
    /// Keys written: files that were new, or had grown since the last copy.
    pub copied: Vec<String>,
    /// Files left as they were in the bucket: already copied, unchanged.
    pub unchanged: usize,
    /// Keys deleted for being older than the retention.
    pub expired: Vec<String>,
}

/// Copies each `.log` file in the configured folder (and its subfolders, one per service) that
/// the bucket doesn't have at its current size, then deletes copies past the retention. A file
/// only grows, so a different size means new lines.
pub async fn drain(today: civil::Date) -> laravel::Result<Drained> {
    let config = laravel::config().section::<LogDrain>().clone();
    let source = PathBuf::from(&config.source);
    let logs = storage::build(LocalDisk::new(&config.source))?;
    let mut drained = Drained::default();
    // Nothing older than this is kept: neither copied, nor left in the bucket.
    let oldest = match config.days {
        0 => None,
        days => Some(today.checked_sub(laravel::time::Span::new().days(i64::from(days)))?),
    };
    let expired = |key: &str| oldest.is_some_and(|oldest| date_of(key).is_some_and(|date| date < oldest));

    for (path, relative) in log_files(&source).await? {
        let key = format!("{PREFIX}/{relative}");
        if expired(&key) {
            continue;
        }
        let size = tokio::fs::metadata(&path).await?.len();
        if storage::exists(&key).await? && storage::size(&key).await? == size {
            drained.unchanged += 1;
            continue;
        }

        // Streamed, so a big day's file needs no more memory than a small one.
        let file = logs.read_stream(&relative).await?;
        storage::write_stream(&key, file.stream).await?;
        drained.copied.push(key);
    }

    if oldest.is_some() {
        let stored: Vec<String> = storage::all_files(PREFIX)?.try_collect().await?;
        for key in stored.into_iter().filter(|key| expired(key)) {
            storage::delete(&key).await?;
            drained.expired.push(key);
        }
    }

    Ok(drained)
}

/// The `.log` files in `source` and in its subfolders, with their path relative to it.
async fn log_files(source: &Path) -> laravel::Result<Vec<(PathBuf, String)>> {
    let mut found = Vec::new();
    let mut folders = vec![(source.to_path_buf(), String::new())];

    while let Some((folder, prefix)) = folders.pop() {
        let mut entries = match tokio::fs::read_dir(&folder).await {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        while let Some(entry) = entries.next_entry().await? {
            let name = entry.file_name().to_string_lossy().to_string();
            let kind = entry.file_type().await?;
            if kind.is_dir() && prefix.is_empty() {
                folders.push((entry.path(), format!("{name}/")));
            } else if kind.is_file() && name.ends_with(".log") {
                found.push((entry.path(), format!("{prefix}{name}")));
            }
        }
    }

    found.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(found)
}

/// The day a log file is for, from its name: `laravel.2026-12-20.log`.
fn date_of(key: &str) -> Option<civil::Date> {
    let name = key.rsplit('/').next()?;
    let date = name.strip_suffix(".log")?.rsplit('.').next()?;

    date.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::date_of;

    #[test]
    fn a_log_files_day_comes_from_its_name() {
        assert_eq!(
            date_of("logs/app/laravel.2026-12-20.log"),
            Some("2026-12-20".parse().unwrap())
        );
        assert_eq!(date_of("logs/laravel.log"), None);
        assert_eq!(date_of("logs/notes.txt"), None);
    }
}
