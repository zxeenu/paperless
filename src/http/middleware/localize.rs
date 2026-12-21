use laravel::axum::body::{Body, to_bytes};
use laravel::http::{Next, Request, Response, StatusCode, middleware};
use serde_json::Value;

use crate::config::domains::Domains;
use crate::i18n;
use crate::tenancy::is_platform_only;

/// The language `request` is answered in: the browser's choice, except on the platform's own
/// pages, which stay English as their screens do: everything under `/platform`, and the platform's
/// domain unless an organization is served there.
pub async fn language_of(request: &Request) -> &'static str {
    let path = request.uri().path();
    let english_only = path == "/platform"
        || path.starts_with("/platform/")
        || (request
            .host()
            .eq_ignore_ascii_case(&laravel::config().section::<Domains>().platform)
            && is_platform_only(&request.host()).await.unwrap_or(true));
    match request.cookie(COOKIE) {
        Some(code) if !english_only => i18n::supported(&code),
        _ => i18n::ENGLISH,
    }
}

/// The browser's choice of language, which the frontend keeps in step with the page.
pub const COOKIE: &str = "language";

/// The largest validation answer worth translating; anything bigger isn't one.
const MAX_ERRORS_BYTES: usize = 1024 * 1024;

/// Answers in the language the page is shown in (`i18n::current`): what handlers say through
/// `tr!`, and the validation errors on the way out, whether flashed for the form or sent as JSON.
/// The platform's own pages stay English, as their screens do.
#[middleware]
pub async fn localize(request: Request, next: Next) -> Response {
    let language = language_of(&request).await;
    i18n::set(language);
    if language == i18n::ENGLISH {
        return next.run(request).await;
    }

    let session = request.session().ok().cloned();
    let earlier = session.as_ref().and_then(|session| session.get::<Value>("errors"));
    let response = next.run(request).await;

    // Only errors this request flashed: ones flashed earlier, still waiting to be shown, would
    // otherwise be flashed again and outstay their page.
    if let Some(session) = session
        && let Some(mut errors) = session.get::<Value>("errors")
        && Some(&errors) != earlier.as_ref()
    {
        translate_messages(language, &mut errors);
        session.flash("errors", errors);
    }

    translate_json_errors(language, response).await
}

/// Every message in a validation answer or error bag, which nests them in objects and lists.
fn translate_messages(language: &str, value: &mut Value) {
    match value {
        Value::String(message) => *message = i18n::validation_message(language, message),
        Value::Array(items) => items.iter_mut().for_each(|item| translate_messages(language, item)),
        Value::Object(entries) => entries.values_mut().for_each(|item| translate_messages(language, item)),
        _ => {}
    }
}

/// A JSON `422` with `errors`, as the framework answers `api` requests, with its messages and
/// summary translated. Anything else passes through untouched.
async fn translate_json_errors(language: &str, response: Response) -> Response {
    let response = response.into_http();
    let is_json = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"));
    if response.status() != StatusCode::UNPROCESSABLE_ENTITY || !is_json {
        return Response::new(response);
    }

    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_ERRORS_BYTES).await else {
        return Response::new(laravel::axum::http::Response::from_parts(parts, Body::empty()));
    };
    let Ok(mut answer) = serde_json::from_slice::<Value>(&bytes) else {
        return Response::new(laravel::axum::http::Response::from_parts(parts, Body::from(bytes)));
    };
    if let Some(errors) = answer.get_mut("errors") {
        translate_messages(language, errors);
        if let Some(Value::String(message)) = answer.get_mut("message") {
            *message = i18n::validation_summary(language, message);
        }
    }

    let body = serde_json::to_vec(&answer).unwrap_or_else(|_| bytes.to_vec());
    parts.headers.remove("content-length");
    Response::new(laravel::axum::http::Response::from_parts(parts, Body::from(body)))
}
