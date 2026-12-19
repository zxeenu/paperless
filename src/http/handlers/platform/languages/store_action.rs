use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::StoreLanguageRequest;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::Language;
use crate::text;

/// Adds a language organizations may use, turned on.
#[post(
    path = "/platform/languages",
    group = Platform,
    body = StoreLanguageRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(inertia: Inertia, request: ValidRequest<StoreLanguageRequest>) -> laravel::Result<HttpResponse> {
    request.ensure_valid()?;

    let language = create!(Language {
        code: request.code.trim(),
        name: text::clean_line(&request.name),
        native_name: text::clean_line(&request.native_name),
        direction: request.direction,
    })
    .await?;

    Ok(inertia
        .flash("message", Message::info(format!("{} was added.", language.name)))
        .back())
}
