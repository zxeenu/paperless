use crate::{
    config::rustfs::RustFs,
    events::{
        document_uploaded::{DocumentRefused, DocumentUploaded},
        signatures::SignatureUploaded,
    },
    http::middleware::{
        ensure_either_trusted_external_domain_or_platform_domain::ensure_either_trusted_external_domain_or_platform_domain,
        ensure_rs_webhook_api_key::ensure_rs_webhook_api_key,
    },
    messages::Message,
    models::{Document, DocumentKind, DynamicPlatformConfig},
};
use laravel::{
    config::Section,
    http::Json,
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
    middleware(ensure_either_trusted_external_domain_or_platform_domain),
    middleware(ensure_rs_webhook_api_key)
)]
pub async fn handler(
    config: Section<RustFs>,
    request: ValidRequest<UploadEndRequest>,
) -> laravel::Result<Json<RustFsWebhookResponse>> {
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

        // The size declared when the upload started isn't binding on storage, so check it again.
        let is_document = document.kind == DocumentKind::Document;
        let max_bytes = DynamicPlatformConfig::max_pdf_upload_bytes().await?;
        if is_document && size_bytes > max_bytes {
            refuse(document, format!("is larger than {} MB", max_bytes / 1024 / 1024)).await?;
            continue;
        }

        // Calculate SHA-256 as the file streams in. Documents are kept in memory too, to check
        // they're PDFs; they're no larger than the limit.
        let mut hasher = Sha256::new();
        let mut bytes = Vec::new();

        while let Some(chunk) = file.stream.next().await {
            let chunk = chunk?;
            hasher.update(&chunk);
            if is_document {
                bytes.extend_from_slice(&chunk);
            }
        }

        if is_document && let Some(reason) = Document::pdf_refusal(&bytes) {
            refuse(document, reason.to_string()).await?;
            continue;
        }

        let digest = hasher.finalize();

        let sha256 = digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>();

        tracing::debug!(key, size_bytes, sha256, "Document integrity calculated");

        let document_id = document.id;
        let tenant_id = document.tenant_id;
        let kind = document.kind;

        if complete_upload(document, size_bytes, sha256).await? {
            match kind {
                DocumentKind::Document => DocumentUploaded { document_id, tenant_id }.dispatch().await?,
                // A signature is checked before it's used, and isn't news to the organization.
                DocumentKind::Signature => SignatureUploaded { document_id }.dispatch().await?,
                // Logos and signed copies are complete when they're created, so storage never
                // completes one.
                DocumentKind::Logo | DocumentKind::Signed => {}
            }

            tracing::info!("Document upload completed: {key}");
        } else {
            tracing::info!("Document already completed: {key}");
        }
    }

    Ok(Json(RustFsWebhookResponse {
        status: "Success".to_string(),
    }))
}

/// Turns away an uploaded file that can't be a document. It's deleted, and the uploader is told
/// why; `reason` follows the filename, such as "isn't a PDF".
async fn refuse(mut document: Document, reason: String) -> laravel::Result<()> {
    tracing::info!(document_id = %document.id, reason, "Uploaded document refused");

    // A rename can land in between; reload and try again, unless it's already been settled.
    let mut attempts = 0;
    while document.versioned_update().deleted_at(Some(laravel::now())).await? == 0 {
        attempts += 1;
        match Document::find(document.id).await? {
            Some(fresh) if fresh.deleted_at.is_none() && fresh.upload_ended.is_none() => document = fresh,
            _ => return Ok(()),
        }
        if attempts == COMPLETE_UPLOAD_ATTEMPTS {
            laravel::abort!(409);
        }
    }
    storage::delete(&document.storage_key).await?;

    if let Some(user_id) = document.created_by_user_id {
        Message::error(format!(
            "{} {reason}, so it wasn't uploaded.",
            document.original_filename
        ))
        .title("Upload refused")
        .send_to(user_id)
        .await?;
    }

    DocumentRefused {
        document_id: document.id,
        tenant_id: document.tenant_id,
    }
    .dispatch()
    .await
}

/// How many times to retry completing an upload when the document keeps changing underneath us.
const COMPLETE_UPLOAD_ATTEMPTS: usize = 3;

/// Records the upload's size and hash, and marks it complete. Returns `false` if another
/// delivery of the webhook already completed it, or the document no longer exists.
///
/// The write is a compare-and-swap on the document's version, so a duplicate webhook can't
/// complete the upload twice. If something else changed the document between loading it and
/// writing (a rename, say), the write misses. Reload and try again, unless the fresh copy shows
/// the upload already completed.
pub async fn complete_upload(mut document: Document, size_bytes: i64, sha256: String) -> laravel::Result<bool> {
    for _ in 0..COMPLETE_UPLOAD_ATTEMPTS {
        let changed = document
            .versioned_update()
            .size_bytes(Some(size_bytes))
            .sha256(Some(sha256.clone()))
            .upload_ended(Some(laravel::now()))
            .await?;

        if changed > 0 {
            return Ok(true);
        }

        let Some(fresh) = Document::find(document.id).await? else {
            return Ok(false);
        };

        if fresh.upload_ended.is_some() {
            return Ok(false);
        }

        document = fresh;
    }

    tracing::warn!(document_id = %document.id, "Gave up completing upload after repeated version conflicts");
    laravel::abort!(409);
}
