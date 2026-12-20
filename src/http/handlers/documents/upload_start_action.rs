use crate::downloads::{Links, SignedUpload, UPLOAD_LINK_LIFETIME};
use crate::models::{Document, DynamicPlatformConfig, Folder, User};
use crate::tenancy::current_tenant_id;
use crate::text;
use laravel::auth::Auth;
use laravel::db;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::http::middleware::Throttle;
use laravel::rate_limit::Limit;
use laravel::str;
use laravel::{
    http::Json,
    model::create,
    time::Timestamp,
    validation::{InvalidInput, ValidRequest, Validate},
};
use route_macros::post;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[validate(authenticated)]
pub struct UploadRequest {
    #[validate(required, max_length(255))]
    pub original_filename: String,
    pub content_type: String,
    /// The file's size, checked against the platform's limit. The upload link is signed for
    /// exactly this size, so storage refuses any other.
    pub size_bytes: i64,
    /// Folders to add the document to, among those the uploader may add to. It shows in them
    /// once its upload finishes.
    #[serde(default)]
    #[validate(distinct)]
    pub folder_ids: Vec<uuid::Uuid>,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct UploadResponse {
    pub key: String,
    pub url: String,
    pub method: String,
    pub headers: BTreeMap<String, String>,
    pub expires_in: u64,
}

impl UploadResponse {
    pub fn new(key: String, upload: SignedUpload) -> Self {
        Self {
            key,
            url: upload.url,
            method: upload.method,
            headers: upload.headers,
            expires_in: UPLOAD_LINK_LIFETIME.as_secs(),
        }
    }
}

#[post(
    path = "/documents/upload/start",
    group = Web,
    body = UploadRequest,
    responses(StatusCode::CREATED, StatusCode::UNPROCESSABLE_ENTITY),
    // Each call hands out a storage URL, so a runaway script can't fill storage.
    middleware(Throttle::per_minute(20).and(Limit::per_hour(200)).bucket("document-uploads")),
)]
pub async fn handler(
    auth: Auth<User>,
    request: ValidRequest<UploadRequest>,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    let user = match auth.user().await? {
        Some(user) => user,
        None => {
            tracing::warn!("User should exist for this route!");
            laravel::abort!(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    let mut errors = InvalidInput::new();
    let max_bytes = DynamicPlatformConfig::max_pdf_upload_bytes().await?;
    if request.content_type != "application/pdf" || !text::names_a_pdf(&request.original_filename) {
        errors.add("original_filename", crate::tr!("documents.onlyPdfFilesCan"));
    } else if request.size_bytes <= 0 {
        errors.add("size_bytes", crate::tr!("documents.theFileIsEmpty"));
    } else if request.size_bytes > max_bytes {
        errors.add(
            "size_bytes",
            crate::tr!("documents.pdfsCanBeAt", maxBytes = max_bytes / 1024 / 1024),
        );
    }
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let folders = Folder::scoped(tenant_id)
        .filter(Folder::id.is_in(&request.folder_ids) & Folder::addable_by(tenant_id, user.id))
        .get()
        .await?;
    if folders.len() != request.folder_ids.len() {
        errors.add("folder_ids", crate::tr!("documents.youCanOnlyAdd"));
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let id = str::uuid();
    let key = Document::storage_key_for(tenant_id, &id.to_string())?;
    tracing::debug!(key);

    let upload = laravel::resolve::<Links>()
        .await?
        .upload(&key, &request.content_type, request.size_bytes)
        .await?;

    let document = db::transaction(async |_| {
        let document = create!(Document {
            created_by_user_id: Some(user.id),
            storage_key: key.clone(),
            original_filename: text::clean_pdf_filename(&request.original_filename),
            content_type: request.content_type.clone(),
            size_bytes: Some(request.size_bytes),
            sha256: None::<String>,
            upload_started: Timestamp::now(),
            upload_ended: None,
            deactivated_at: None,
            deactivated_by_user_id: None,
            deleted_at: None,
            deleted_by_user_id: None,
        })
        .await?;
        for folder in &folders {
            folder.file(&[document.id], user.id).await?;
        }

        Ok(document)
    })
    .await?;

    // Created: the document's record exists, waiting for its file.
    Ok((
        StatusCode::CREATED,
        Json(UploadResponse::new(document.storage_key, upload)),
    ))
}
