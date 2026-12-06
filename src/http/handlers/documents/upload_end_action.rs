use crate::{
    config::rustfs::RustFs, events::document_uploaded::DocumentUploaded,
    http::middleware::ensure_either_trusted_external_domain_or_platform_domain::ensure_either_trusted_external_domain_or_platform_domain,
    models::Document,
};
use laravel::{
    config::Section,
    http::Json,
    model::update,
    storage,
    stream::StreamExt,
    validation::{ValidRequest, Validate},
};
use route_macros::post;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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

/// RustFS S3 webhook implementation.
#[post(
    path = "/webhooks/rustfs",
    group = Api,
    body = UploadEndRequest,
    middleware(ensure_either_trusted_external_domain_or_platform_domain)
)]
pub async fn handler(
    config: Section<RustFs>,
    request: ValidRequest<UploadEndRequest>,
) -> laravel::Result<Json<RustFsWebhookResponse>> {
    let authorization = request.request().header("authorization").unwrap_or_default();

    if authorization != format!("Bearer {}", config.webhook_token) {
        laravel::abort!(401);
    }

    for record in &request.records {
        if !record.event_name.starts_with("s3:ObjectCreated:") {
            continue;
        }

        if record.s3.bucket.name != config.bucket {
            continue;
        }

        let key = urlencoding::decode(&record.s3.object.key)
            .map_err(|_| laravel::abort(400))?
            .into_owned();

        if !key.starts_with("documents/") {
            continue;
        }

        let Some(document) = Document::query().filter(Document::storage_key.eq(&key)).first().await? else {
            tracing::info!("Document not found: {key}");
            continue;
        };

        if document.upload_ended.is_some() {
            tracing::info!("Document already completed: {key}");
            continue;
        }

        // Open the uploaded object as a stream.
        let mut file = storage::read_stream(&key).await?;

        // Get the actual stored file size.
        let size_bytes = i64::try_from(file.metadata.size).map_err(|_| laravel::abort(413))?;

        // Calculate SHA-256 without loading the entire file into memory.
        let mut hasher = Sha256::new();

        while let Some(chunk) = file.stream.next().await {
            hasher.update(chunk?);
        }

        let digest = hasher.finalize();

        let sha256 = digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>();

        tracing::debug!(key, size_bytes, sha256, "Document integrity calculated");

        // Only complete an upload once.
        let updated = update!(
            Document::query()
                .filter(
                    Document::id.eq(document.id)
                        & Document::upload_ended.is_null()
                )
            {
                size_bytes: size_bytes,
                sha256: sha256,
                upload_ended: laravel::now(),
            }
        )
        .await?;

        if updated > 0 {
            DocumentUploaded {
                document_id: document.id,
            }
            .dispatch()
            .await?;

            tracing::info!("Document upload completed: {key}");
        } else {
            tracing::info!("Document already completed: {key}");
        }
    }

    Ok(Json(RustFsWebhookResponse {
        status: "Success".to_string(),
    }))
}
