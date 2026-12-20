use laravel::auth::Authenticated;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use laravel::storage;
use laravel::stream::TryStreamExt;
use route_macros::get;
use serde::Serialize;
use serde_json::Value;

use crate::models::User;

/// The most entries one view shows, newest first.
const SHOWN: usize = 500;
/// The biggest file read for viewing.
const MAX_BYTES: u64 = 32 * 1024 * 1024;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct LogsQuery {
    /// The file to show, as listed in `files`; the newest when missing.
    pub file: Option<String>,
    /// `error` for errors only, `warn` for warnings only.
    pub level: Option<String>,
    /// Matches anywhere in an entry's line.
    #[default]
    #[validate(max_length(200))]
    pub search: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct LogsPageProps {
    pub title: String,
    /// The copies in storage, newest day first.
    pub files: Vec<LogFile>,
    /// The file shown.
    pub file: Option<String>,
    pub entries: Vec<LogEntry>,
    /// How many entries matched, of which `entries` holds the newest `SHOWN`.
    pub matched: u64,
    /// Why the file couldn't be shown, such as being too big.
    pub problem: Option<String>,
    pub filters: LogsQuery,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct LogFile {
    pub key: String,
    /// The service that wrote it (`app`, `queue`, `scheduler`, `reverb`); `None` in development.
    pub service: Option<String>,
    /// Its day, from its name.
    pub date: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct LogEntry {
    pub time: Option<String>,
    pub level: Option<String>,
    pub message: String,
    /// The module that logged it.
    pub target: Option<String>,
    pub request_method: Option<String>,
    pub request_path: Option<String>,
    pub request_id: Option<String>,
    /// The job, command or scheduled task that logged it, when it wasn't a request.
    pub context: Option<String>,
    pub error_type: Option<String>,
    pub error_location: Option<String>,
    pub error_causes: Vec<String>,
    /// The line as written, for anything the fields above leave out.
    pub raw: String,
}

/// The app's warnings and errors, as `logs:drain` copied them to storage: each day's file per
/// service, and one file's entries, newest first.
#[get(path = "/platform/logs", group = Platform, props = LogsPageProps, query = LogsQuery)]
pub async fn handler(_admin: Authenticated<User>, Query(filters): Query<LogsQuery>) -> laravel::Result<Page> {
    let mut keys: Vec<String> = storage::all_files("logs")?.try_collect().await?;
    keys.retain(|key| key.ends_with(".log"));
    let mut files: Vec<LogFile> = keys.into_iter().map(log_file).collect();
    files.sort_by(|a, b| b.date.cmp(&a.date).then(a.service.cmp(&b.service)));

    // Only a listed file is read: the key comes from the query string. A search without a file,
    // as an alert's link to its request id, looks through each service's file for the newest day.
    let candidates: Vec<&LogFile> = match &filters.file {
        Some(key) => files.iter().filter(|file| &file.key == key).collect(),
        None if filters.search.trim().is_empty() => files.first().into_iter().collect(),
        None => files.iter().take_while(|file| file.date == files[0].date).collect(),
    };

    let (mut file, mut entries, mut matched, mut problem) = (None, Vec::new(), 0, None);
    for candidate in candidates {
        let (matching, unreadable) = match storage::get_with_limit(&candidate.key, MAX_BYTES).await {
            Ok(contents) => (matching(&contents, &filters), None),
            Err(error) => (Vec::new(), Some(format!("This file couldn't be read: {error}"))),
        };
        if file.is_none() || !matching.is_empty() {
            file = Some(candidate.key.clone());
            problem = unreadable;
            matched = matching.len() as u64;
            entries = matching.into_iter().take(SHOWN).collect();
        }
        if !entries.is_empty() {
            break;
        }
    }

    Ok(inertia::render(
        "Platform/Logs/Index",
        LogsPageProps {
            title: "Logs".to_string(),
            files,
            file,
            entries,
            matched,
            problem,
            filters,
        },
    ))
}

/// A file's entries that pass the filters, newest first.
fn matching(contents: &[u8], filters: &LogsQuery) -> Vec<LogEntry> {
    let search = filters.search.trim().to_lowercase();

    String::from_utf8_lossy(contents)
        .lines()
        .rev()
        .filter(|line| !line.trim().is_empty())
        .map(log_entry)
        .filter(|entry| {
            filters
                .level
                .as_ref()
                .is_none_or(|level| entry.level.as_ref() == Some(level))
        })
        .filter(|entry| search.is_empty() || entry.raw.to_lowercase().contains(&search))
        .collect()
}

/// `logs/app/laravel.2026-12-20.log` as its service and day.
fn log_file(key: String) -> LogFile {
    let parts: Vec<&str> = key.split('/').collect();
    let service = (parts.len() == 3).then(|| parts[1].to_string());
    let date = parts
        .last()
        .and_then(|name| name.strip_suffix(".log"))
        .and_then(|stem| stem.rsplit('.').next())
        .filter(|date| date.parse::<laravel::time::civil::Date>().is_ok())
        .map(str::to_string);

    LogFile { key, service, date }
}

/// One line of the `daily` channel's JSON (`LOG_FORMAT=json`); a line in any other format is
/// kept whole as its message.
fn log_entry(line: &str) -> LogEntry {
    let Ok(json) = serde_json::from_str::<Value>(line) else {
        return LogEntry {
            time: None,
            level: None,
            message: line.to_string(),
            target: None,
            request_method: None,
            request_path: None,
            request_id: None,
            context: None,
            error_type: None,
            error_location: None,
            error_causes: Vec::new(),
            raw: line.to_string(),
        };
    };
    let text = |value: &Value| value.as_str().map(str::to_string);
    let context = ["job", "command", "scheduled_task", "workflow"]
        .iter()
        .find_map(|kind| json.get(*kind).map(|span| (kind, span)))
        .map(|(kind, span)| match span.get("name").and_then(Value::as_str) {
            Some(name) => format!("{kind} {name}"),
            None => kind.to_string(),
        });

    LogEntry {
        time: text(&json["time"]),
        level: text(&json["level"]),
        message: text(&json["message"]).unwrap_or_default(),
        target: text(&json["target"]),
        request_method: text(&json["request"]["method"]),
        request_path: text(&json["request"]["path"]),
        request_id: text(&json["request"]["id"]),
        context,
        error_type: text(&json["error"]["type"]),
        error_location: text(&json["error"]["location"]),
        error_causes: json["error"]["causes"]
            .as_array()
            .map(|causes| causes.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default(),
        raw: line.to_string(),
    }
}
