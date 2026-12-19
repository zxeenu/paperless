use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use super::UpdateLanguageRequest;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::Language;
use crate::text;

/// Renames a language, changes its direction, or turns it on or off. Turned off, it's offered
/// nowhere, but what was written in it is kept for when it's turned back on.
#[patch(
    path = "/platform/languages/{language}",
    group = Platform,
    body = UpdateLanguageRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    inertia: Inertia,
    Bound(mut language): Bound<Language>,
    request: ValidRequest<UpdateLanguageRequest>,
) -> laravel::Result<HttpResponse> {
    language
        .update()
        .name(text::clean_line(&request.name))
        .native_name(text::clean_line(&request.native_name))
        .direction(request.direction)
        .enabled(request.enabled)
        .await?;

    Ok(inertia
        .flash("message", Message::info(format!("{} was saved.", language.name)))
        .back())
}
