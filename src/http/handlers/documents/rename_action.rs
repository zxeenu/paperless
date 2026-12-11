use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::http::StatusCode;
use laravel::routing::Bound;
use laravel::validation::{ValidRequest, Validate};
use route_macros::patch;
use serde::{Deserialize, Serialize};

use crate::http::middleware::{EnsureTenantOwnership, EnsureVersion, LockModel};
use crate::models::Document;
use crate::models::User;
use crate::text;

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[validate(authenticated)]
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

#[patch(
    path = "/documents/{document}",
    group = Web,
    body = RenameDocumentRequest,
    responses(StatusCode::OK),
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

    if !document.is_uploaded_by(user.id) {
        laravel::abort!(StatusCode::FORBIDDEN, "Only the document's uploader can rename it.");
    }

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
