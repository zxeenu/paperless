//! A document's file, served through the app so every request is authorized, named after the
//! document, and logged.

pub mod show_action;

use laravel::http::{Method, Request};

/// Whether to save the file rather than show it in the browser.
#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct FileQuery {
    #[default = false]
    pub download: bool,
}

/// Whether the request fetches the file from its start: a browser's PDF viewer reads a large file
/// in byte ranges, and only its first request is a new download worth a log entry.
pub fn fetches_from_the_start(request: &Request) -> bool {
    request.method() != Method::HEAD
        && request
            .header("range")
            .is_none_or(|range| range.trim().starts_with("bytes=0-"))
}
