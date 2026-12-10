//! Finishing uploads that went straight to storage through a presigned URL: checking the file,
//! then completing the document or turning it away. Storage's webhook does it as soon as the file
//! lands; [`crate::jobs::CheckStaleUploads`] catches the ones whose webhook never came.

use laravel::http::StatusCode;
use laravel::storage;
use laravel::stream::StreamExt;
use sha2::{Digest, Sha256};

use crate::events::document_uploaded::{DocumentRefused, DocumentUploaded};
use crate::events::logos::LogoUploaded;
use crate::events::signatures::SignatureUploaded;
use crate::messages::Message;
use crate::models::{Document, DocumentKind, DynamicPlatformConfig, NotificationType};
use crate::notifications::{Notification, notify};

/// How many times to retry a write when the document keeps changing underneath us.
const WRITE_ATTEMPTS: usize = 3;

/// Checks a document's stored file and completes the upload, or refuses the file when it can't be
/// a document. Does nothing to uploads that are already settled.
pub async fn finish(document: Document) -> laravel::Result<()> {
    if document.upload_ended.is_some() || document.deleted_at.is_some() {
        tracing::info!(key = document.storage_key, "Document already completed");
        return Ok(());
    }

    let mut file = storage::read_stream(&document.storage_key).await?;
    let size_bytes = i64::try_from(file.metadata.size).map_err(|_| laravel::abort(StatusCode::PAYLOAD_TOO_LARGE))?;

    // The size declared when the upload started isn't binding on storage, so check it again.
    let is_document = document.kind == DocumentKind::Document;
    let max_bytes = DynamicPlatformConfig::max_pdf_upload_bytes().await?;
    if is_document && size_bytes > max_bytes {
        return refuse(document, format!("is larger than {} MB", max_bytes / 1024 / 1024)).await;
    }

    // Documents are kept in memory as they stream in, to check they're PDFs; they're no larger
    // than the limit.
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
        return refuse(document, reason.to_string()).await;
    }

    let sha256 = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    tracing::debug!(
        key = document.storage_key,
        size_bytes,
        sha256,
        "Document integrity calculated"
    );

    let (document_id, tenant_id, kind, key) = (
        document.id,
        document.tenant_id,
        document.kind,
        document.storage_key.clone(),
    );

    if !complete_upload(document, size_bytes, sha256).await? {
        tracing::info!(key, "Document already completed");
        return Ok(());
    }

    match kind {
        DocumentKind::Document => DocumentUploaded { document_id, tenant_id }.dispatch().await?,
        // A signature is checked before it's used, and isn't news to the organization.
        DocumentKind::Signature => SignatureUploaded { document_id }.dispatch().await?,
        // A logo is checked before it's shown, like a signature.
        DocumentKind::Logo => LogoUploaded { document_id }.dispatch().await?,
        // Signed copies are complete when they're created, so storage never completes one.
        DocumentKind::Signed => {}
    }
    tracing::info!(key, "Document upload completed");

    Ok(())
}

/// Turns away an uploaded file that can't be a document. It's deleted, and the uploader is told
/// why; `reason` follows the filename, such as "isn't a PDF".
pub async fn refuse(document: Document, reason: String) -> laravel::Result<()> {
    tracing::info!(document_id = %document.id, reason, "Uploaded document refused");

    let Some(document) = delete_unfinished(document).await? else {
        return Ok(());
    };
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

/// Removes an upload whose file never arrived in storage, and tells the uploader.
pub async fn abandon(document: Document) -> laravel::Result<()> {
    tracing::info!(document_id = %document.id, "Upload never arrived; removing it");

    let Some(document) = delete_unfinished(document).await? else {
        return Ok(());
    };
    // A file that arrives after all would otherwise be left behind.
    storage::delete(&document.storage_key).await?;

    if let Some(user_id) = document.created_by_user_id {
        notify(
            document.tenant_id,
            &[user_id],
            Notification {
                r#type: NotificationType::UploadFailed,
                title: format!("{} wasn't uploaded", document.original_filename),
                body: format!(
                    "The upload of {} never finished, so it was removed. Upload it again if you still need it.",
                    document.original_filename
                ),
                path: (document.kind == DocumentKind::Document).then(|| "/documents".to_string()),
            },
        )
        .await?;
    }

    if document.kind == DocumentKind::Document {
        DocumentRefused {
            document_id: document.id,
            tenant_id: document.tenant_id,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

/// Records the upload's size and hash, and marks it complete. Returns `false` if another
/// delivery of the webhook already completed it, or the document no longer exists.
///
/// The write is a compare-and-swap on the document's version, so a duplicate webhook can't
/// complete the upload twice. If something else changed the document between loading it and
/// writing (a rename, say), the write misses. Reload and try again, unless the fresh copy shows
/// the upload already completed.
pub async fn complete_upload(mut document: Document, size_bytes: i64, sha256: String) -> laravel::Result<bool> {
    for _ in 0..WRITE_ATTEMPTS {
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
    laravel::abort!(StatusCode::CONFLICT);
}

/// Soft-deletes an upload that hasn't finished. A rename can land in between, so it reloads and
/// tries again; returns `None` when the upload was settled meanwhile.
async fn delete_unfinished(mut document: Document) -> laravel::Result<Option<Document>> {
    for _ in 0..WRITE_ATTEMPTS {
        if document.versioned_update().deleted_at(Some(laravel::now())).await? > 0 {
            return Ok(Some(document));
        }

        match Document::find(document.id).await? {
            Some(fresh) if fresh.deleted_at.is_none() && fresh.upload_ended.is_none() => document = fresh,
            _ => return Ok(None),
        }
    }

    laravel::abort!(StatusCode::CONFLICT);
}
