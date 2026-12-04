use crate::{events::document_uploaded::DocumentUploaded, models::Document};
use laravel::{http::Json, http::Request, model::update, validation::Validate};
use route_macros::post;
use serde::{Deserialize, Serialize};
use std::env;
use ts_rs::TS;

#[derive(Deserialize, Validate)]
pub struct UploadEndRequest {
    #[serde(rename = "Records")]
    pub records: Vec<UploadEventRecord>,
}

#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct UploadEventRecord {
    pub event_name: String,
    pub s3: S3Event,
}

#[derive(Deserialize, Validate)]
pub struct S3Event {
    pub bucket: S3Bucket,
    pub object: S3Object,
}

#[derive(Deserialize, Validate)]
pub struct S3Bucket {
    pub name: String,
}

#[derive(Deserialize, Validate)]
pub struct S3Object {
    pub key: String,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema, TS)]
#[ts(export, rename = "RustFsWebhookResponse")]
pub struct RustFsWebhookResponse {
    pub status: String,
}

#[post(path = "/webhooks/rustfs", group = Api)]
pub async fn handler(request: Request) -> laravel::Result<Json<RustFsWebhookResponse>> {
    let token = env::var("RUSTFS_WEBHOOK_TOKEN")?;
    let authorization = request.header("authorization").unwrap_or_default();

    if authorization != format!("Bearer {token}") {
        laravel::abort!(401);
    }

    let bucket = env::var("AWS_BUCKET")?;
    let input = request.parse::<UploadEndRequest>()?;

    for record in input.records {
        if !record.event_name.starts_with("s3:ObjectCreated:") {
            continue;
        }

        if record.s3.bucket.name != bucket {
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

        let updated = update!(
            Document::query()
                .filter(
                    Document::id.eq(document.id)
                        & Document::upload_ended.is_null()
                )
            {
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
