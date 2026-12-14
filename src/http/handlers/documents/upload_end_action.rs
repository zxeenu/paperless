use crate::{
    config::rustfs::RustFs,
    http::middleware::{
        ensure_either_trusted_external_domain_or_platform_domain::ensure_either_trusted_external_domain_or_platform_domain,
        ensure_rs_webhook_api_key::ensure_rs_webhook_api_key,
    },
    jobs::FinishUpload,
    models::Document,
};
use laravel::http::StatusCode;
use laravel::{
    config::Section,
    http::Json,
    validation::{ValidRequest, Validate},
};
use route_macros::post;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[validate(anyone)]
pub struct UploadEndRequest {
    #[serde(rename = "Records")]
    pub records: Vec<UploadEventRecord>,
}

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UploadEventRecord {
    pub event_name: String,
    pub s3: S3Event,
}

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
pub struct S3Event {
    pub bucket: S3Bucket,
    pub object: S3Object,
}

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
pub struct S3Bucket {
    pub name: String,
}

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
pub struct S3Object {
    pub key: String,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct RustFsWebhookResponse {
    pub status: String,
}

/// Storage (RustFS) tells us a file arrived. Each upload is queued to be finished, so this answers
/// at once and leaves retrying a slow or failing storage read to the job.
#[post(
    path = "/webhooks/rustfs",
    group = Api,
    body = UploadEndRequest,
    responses(StatusCode::ACCEPTED),
    middleware(ensure_either_trusted_external_domain_or_platform_domain),
    middleware(ensure_rs_webhook_api_key)
)]
pub async fn handler(
    config: Section<RustFs>,
    request: ValidRequest<UploadEndRequest>,
) -> laravel::Result<(StatusCode, Json<RustFsWebhookResponse>)> {
    for record in &request.records {
        if !record.event_name.starts_with("s3:ObjectCreated:") {
            continue;
        }

        if record.s3.bucket.name != config.bucket {
            continue;
        }

        let key = urlencoding::decode(&record.s3.object.key)
            .map_err(|_| laravel::abort(StatusCode::BAD_REQUEST))?
            .into_owned();

        if !Document::is_document_key(&key) {
            continue;
        }

        FinishUpload { key }.dispatch().await?;
    }

    // Accepted: the uploads are queued to be finished, not finished yet.
    Ok((
        StatusCode::ACCEPTED,
        Json(RustFsWebhookResponse {
            status: "Success".to_string(),
        }),
    ))
}
