use crate::billing::CurrentPlan;
use crate::downloads::{Links, SignedUpload, UPLOAD_LINK_LIFETIME};
use crate::models::{Document, DynamicPlatformConfig, Folder, User};
use crate::tenancy::CurrentTenant;
use crate::text;
use laravel::auth::Authenticated;
use laravel::db;
use laravel::db::sqlx::types::uuid;
use laravel::http::middleware::Throttle;
use laravel::http::{Request, StatusCode};
use laravel::rate_limit::Limit;
use laravel::str;
use laravel::{
    http::Json,
    model::create,
    time::Timestamp,
    validation::{Field, Rule, RuleError, Rules, ValidRequest, ValidatesRequest, ValidationRule, invalid},
};
use route_macros::post;
use serde::Serialize;
use std::collections::BTreeMap;

#[laravel::input]
#[derive(laravel_openapi::schemars::JsonSchema)]
pub struct UploadRequest {
    #[validate(required, max_length(255), Pdf)]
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

impl ValidatesRequest for UploadRequest {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let max_bytes = DynamicPlatformConfig::max_pdf_upload_bytes().await?;

        Ok(rules.field(
            "size_bytes",
            [
                Rule::min_value(1).message(crate::tr!("documents.theFileIsEmpty")),
                Rule::max_value(max_bytes)
                    .message(crate::tr!("documents.pdfsCanBeAt", maxBytes = max_bytes / 1024 / 1024)),
            ],
        ))
    }
}

/// A file name ending in `.pdf`, declared as `application/pdf` in `content_type`.
struct Pdf;

impl ValidationRule for Pdf {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let named_a_pdf = field
            .value
            .and_then(|value| value.as_str())
            .is_some_and(text::names_a_pdf);
        let declared_a_pdf = field
            .get("content_type")
            .and_then(|value| value.as_str())
            .is_some_and(|content_type| content_type == "application/pdf");

        if named_a_pdf && declared_a_pdf {
            Ok(())
        } else {
            Err(field.reject(crate::tr!("documents.onlyPdfFilesCan")))
        }
    }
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

/// Starts uploading a document: records it and hands out a storage URL to send the PDF to. The
/// uploader may file it only in folders they can add to. Refuses (`409`) a document that won't
/// fit in the plan's storage.
#[post(
    path = "/documents/uploads",
    group = Web,
    body = UploadRequest,
    responses(StatusCode::CREATED, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    // Each call hands out a storage URL, so a runaway script can't fill storage.
    middleware(Throttle::per_minute(20).and(Limit::per_hour(200)).bucket("document-uploads")),
)]
pub async fn handler(
    CurrentTenant(tenant): CurrentTenant,
    user: Authenticated<User>,
    plan: CurrentPlan,
    request: ValidRequest<UploadRequest>,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    plan.ensure_room(request.size_bytes).await?;
    let folders = Folder::scoped(tenant.id)
        .filter(Folder::id.is_in(&request.folder_ids) & Folder::addable_by(tenant.id, user.id))
        .get()
        .await?;
    if folders.len() != request.folder_ids.len() {
        invalid!(folder_ids => crate::tr!("documents.youCanOnlyAdd"));
    }

    let id = str::uuid();
    let key = Document::storage_key_for(tenant.id, &id.to_string())?;
    tracing::debug!(key);

    let upload = laravel::resolve::<Links>()
        .await?
        .upload(&key, &request.content_type, request.size_bytes)
        .await?;

    let document = db::transaction(async |_| {
        let document = create!(Document {
            tenant_id: tenant.id,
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
            folder.file(&[document.id], &user).await?;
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
