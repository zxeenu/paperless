pub mod destroy_action;
pub mod show_action;
pub mod store_action;

use laravel::http::{Json, Request, StatusCode};
use laravel::storage::{self, FileResponse};
use laravel::validation::{Rule, Rules, ValidatesRequest};

use crate::billing::CurrentPlan;
use crate::downloads::Links;
use crate::http::handlers::document_uploads::store_action::UploadResponse;
use crate::listeners::logos::{LOGO_TYPES, MAX_LOGO_BYTES};
use crate::models::{Document, Tenant, User};

/// The logo about to be uploaded straight to storage. The file is checked again once it's there:
/// it must really be an image of this type.
#[laravel::input]
#[derive(laravel_openapi::schemars::JsonSchema)]
pub struct StoreLogoRequest {
    /// `image/png`, `image/jpeg`, `image/gif`, `image/webp` or `image/bmp`. Not SVG, which can
    /// carry scripts.
    #[validate(required, max_length(50))]
    pub content_type: String,
    pub size_bytes: i64,
}

impl ValidatesRequest for StoreLogoRequest {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules
            .field(
                "content_type",
                [Rule::one_of(LOGO_TYPES.iter().copied()).message(crate::tr!("organization.logosMustBePng"))],
            )
            .field(
                "size_bytes",
                [
                    Rule::min_value(1).message(crate::tr!("organization.theImageIsEmpty")),
                    Rule::max_value(MAX_LOGO_BYTES).message(crate::tr!("organization.logosCanBeAt")),
                ],
            ))
    }
}

/// Records a pending logo for `tenant` and hands out where to upload it. Refuses (`409`) one that
/// won't fit in the plan's storage.
pub async fn start_upload(
    tenant: &Tenant,
    request: &StoreLogoRequest,
    by: &User,
) -> laravel::Result<(StatusCode, Json<UploadResponse>)> {
    CurrentPlan::load(tenant.id)
        .await?
        .ensure_room(request.size_bytes)
        .await?;
    let logo = tenant.start_logo(&request.content_type, request.size_bytes, by).await?;
    // Storage keeps the type the upload declares, and the check compares the file with it.
    let upload = laravel::resolve::<Links>()
        .await?
        .upload(&logo.storage_key, &request.content_type, request.size_bytes)
        .await?;

    // Created: the logo's document record exists, waiting for its image.
    Ok((StatusCode::CREATED, Json(UploadResponse::new(logo.storage_key, upload))))
}

/// Serves `tenant`'s logo, or `404` when it has none.
pub async fn logo_response(tenant: &Tenant) -> laravel::Result<FileResponse> {
    let document_id = tenant
        .logo_document_id
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let logo = Document::scoped(tenant.id).find_or_fail(document_id).await?;

    Ok(storage::response(&logo.storage_key)?.content_type(logo.content_type))
}
