use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::http::StatusCode;
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;
use serde::Serialize;

use crate::http::middleware::{EnsureTenantOwnership, EnsureVersion, LockModel};
use crate::models::User;
use crate::models::{Document, DocumentPolicy};
use crate::text;

#[laravel::input]
#[validate(authenticated)]
#[derive(laravel_openapi::schemars::JsonSchema)]
pub struct RenameDocumentRequest {
    #[validate(required, max_length(255))]
    pub original_filename: String,
    /// The version the client was editing. Checked by `EnsureVersion`.
    pub version: i64,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct RenameDocumentResponse {
    pub id: uuid::Uuid,
    pub original_filename: String,
    pub version: i64,
}

/// Renames a document, from the version the client last saw. Only whoever may rename it
/// (`DocumentPolicy::rename`).
#[patch(
    path = "/documents/{document}",
    group = Web,
    body = RenameDocumentRequest,
    responses(StatusCode::OK, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(EnsureTenantOwnership::<Document>::new()),
    middleware(LockModel::<Document>::new()),
    middleware(EnsureVersion::<Document>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(document): Bound<Document>,
    request: ValidRequest<RenameDocumentRequest>,
) -> laravel::Result<Json<RenameDocumentResponse>> {
    document.ensure_is_document()?;

    user.authorize(DocumentPolicy::rename, &document).await?;

    let original_filename = text::clean_pdf_filename(&request.original_filename);

    if !document.rename(original_filename.clone()).await? {
        laravel::abort!(StatusCode::CONFLICT);
    }

    Ok(Json(RenameDocumentResponse {
        id: document.id,
        original_filename,
        version: document.version + 1,
    }))
}
