use laravel::db::{self, sqlx::types::uuid};
use laravel::model::{create, model};
use laravel::time::Timestamp;
use serde_json::Value;

/// The most kinds kept. Reports come from anyone, so past this, new kinds are dropped and only the
/// ones already known are counted.
pub const MAX_KINDS: u64 = 1000;

/// The longest report kept as a sample.
const MAX_SAMPLE_BYTES: usize = 4096;

/// One kind of Content-Security-Policy violation browsers reported: what was blocked, by which
/// directive, on which page, and how often. Ops are alerted when a new kind appears
/// (`ops::check_health`).
#[model]
pub struct CspViolation {
    pub id: uuid::Uuid,
    pub directive: String,
    pub blocked: String,
    pub page: String,
    pub source: Option<String>,
    pub sample: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub occurrences: i32,
    pub first_seen_at: Timestamp,
    pub last_seen_at: Timestamp,
}

/// The parts of a browser's report that tell one violation from another.
#[derive(Debug, PartialEq, Eq)]
pub struct CspReport {
    pub directive: String,
    pub blocked: String,
    pub page: String,
    pub source: Option<String>,
}

impl CspReport {
    /// Reads a `report-uri` report (`{"csp-report": {...}}`) or a Reporting API one
    /// (`[{"type": "csp-violation", "body": {...}}]`); `None` for anything else.
    pub fn parse(body: &[u8]) -> Option<Self> {
        let json: Value = serde_json::from_slice(body).ok()?;
        let (report, legacy) = match &json {
            Value::Object(object) if object.contains_key("csp-report") => (object.get("csp-report")?, true),
            Value::Array(reports) => (reports.first()?.get("body")?, false),
            _ => return None,
        };
        let field = |legacy_name: &str, name: &str| {
            report
                .get(if legacy { legacy_name } else { name })
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
        };

        let directive = field("effective-directive", "effectiveDirective")
            .or_else(|| field("violated-directive", "effectiveDirective"))?
            .split_whitespace()
            .next()?
            .to_lowercase();
        let blocked = field("blocked-uri", "blockedURL").map_or("inline".to_string(), blocked_kind);
        let page = page_path(field("document-uri", "documentURL")?);
        let source = field("source-file", "sourceFile").map(|file| {
            let line = report
                .get(if legacy { "line-number" } else { "lineNumber" })
                .and_then(Value::as_u64);
            let file = strip_query(file);
            match line {
                Some(line) => format!("{file}:{line}"),
                None => file.to_string(),
            }
        });

        Some(Self {
            directive: cut(&directive, 100),
            blocked: cut(&blocked, 255),
            page: cut(&page, 255),
            source: source.map(|source| cut(&source, 255)),
        })
    }
}

impl CspViolation {
    /// Counts `report`, adding its kind if it's new (and there's room). Returns whether it was new.
    pub async fn record(
        report: CspReport,
        body: &[u8],
        ip_address: Option<String>,
        user_agent: Option<String>,
    ) -> laravel::Result<bool> {
        let now = laravel::now().timestamp();
        let known = CspViolation::query()
            .filter(
                CspViolation::directive.eq(&report.directive)
                    & CspViolation::blocked.eq(&report.blocked)
                    & CspViolation::page.eq(&report.page),
            )
            .first()
            .await?;

        if let Some(known) = known {
            let id = known.id;
            db::query!("UPDATE csp_violations SET occurrences = occurrences + 1 WHERE id = {id}")
                .update()
                .await?;
            CspViolation::query()
                .filter(CspViolation::id.eq(id))
                .update()
                .last_seen_at(now)
                .await?;
            return Ok(false);
        }

        if CspViolation::query().count().await? >= MAX_KINDS {
            return Ok(false);
        }

        let sample = String::from_utf8_lossy(&body[..body.len().min(MAX_SAMPLE_BYTES)]).into_owned();
        create!(CspViolation {
            directive: report.directive,
            blocked: report.blocked,
            page: report.page,
            source: report.source,
            sample: sample,
            ip_address: ip_address,
            user_agent: user_agent,
            occurrences: 1,
            first_seen_at: now,
            last_seen_at: now,
        })
        .await?;

        Ok(true)
    }
}

/// What was blocked, coarse enough that one cause is one kind: `inline`, `eval`, a scheme such
/// as `data`, or a URL's origin.
fn blocked_kind(blocked: &str) -> String {
    let blocked = blocked.to_lowercase();
    match blocked.split_once("://") {
        Some((scheme, rest)) => {
            let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
            format!("{scheme}://{host}")
        }
        None => blocked.trim_end_matches(':').to_string(),
    }
}

/// A page's path without its query, with ids (UUIDs and numbers) replaced by `{id}`, so the same
/// page counts as one.
fn page_path(url: &str) -> String {
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("/", |start| &rest[start..]),
        None => url,
    };
    let path = strip_query(path);

    path.split('/')
        .map(|segment| {
            let is_id = (!segment.is_empty() && segment.chars().all(|c| c.is_ascii_digit()))
                || uuid::Uuid::parse_str(segment).is_ok();
            if is_id { "{id}" } else { segment }
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn strip_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or_default()
}

fn cut(text: &str, chars: usize) -> String {
    text.chars().take(chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_in_either_format_become_the_same_kind() {
        let legacy = br#"{"csp-report":{"document-uri":"https://acme.paperless.test/documents/3f1c2a9e-1b7d-4c55-9f0e-5b2f4d8e6a10?tab=2","violated-directive":"script-src-elem","effective-directive":"script-src-elem","blocked-uri":"https://evil.example/x.js?v=1","source-file":"https://acme.paperless.test/build/app.js?v=3","line-number":12}}"#;
        let modern = br#"[{"type":"csp-violation","body":{"documentURL":"https://other.paperless.test/documents/9d0a6c51-2b8e-4f7a-8c3d-1e2f3a4b5c6d","effectiveDirective":"script-src-elem","blockedURL":"https://evil.example/y.js","sourceFile":"https://acme.paperless.test/build/app.js","lineNumber":12}}]"#;

        let expected = CspReport {
            directive: "script-src-elem".to_string(),
            blocked: "https://evil.example".to_string(),
            page: "/documents/{id}".to_string(),
            source: Some("https://acme.paperless.test/build/app.js:12".to_string()),
        };
        assert_eq!(CspReport::parse(legacy), Some(expected));
        assert_eq!(
            CspReport::parse(modern).map(|report| report.page),
            Some("/documents/{id}".to_string())
        );
    }

    #[test]
    fn inline_code_and_schemes_are_named_as_such() {
        let report = |blocked: &str| {
            let body = format!(
                r#"{{"csp-report":{{"document-uri":"https://x.test/","violated-directive":"script-src","blocked-uri":"{blocked}"}}}}"#
            );
            CspReport::parse(body.as_bytes()).map(|report| report.blocked)
        };

        assert_eq!(report("inline"), Some("inline".to_string()));
        assert_eq!(report("eval"), Some("eval".to_string()));
        assert_eq!(report("data"), Some("data".to_string()));
        assert_eq!(
            page_path("https://x.test/workflows/42/review"),
            "/workflows/{id}/review"
        );
    }

    #[test]
    fn anything_else_is_ignored() {
        assert_eq!(CspReport::parse(b"not json"), None);
        assert_eq!(CspReport::parse(br#"{"hello":"world"}"#), None);
        assert_eq!(CspReport::parse(br#"{"csp-report":{"blocked-uri":"inline"}}"#), None);
    }
}
