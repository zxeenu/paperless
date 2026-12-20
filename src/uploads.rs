//! Finishing uploads that went straight to storage through a presigned URL: checking its size,
//! scanning it for malware, inspecting it in the sandbox, then completing the document or turning
//! it away. All of it runs on the queue. Storage's webhook
//! does it as soon as the file lands; [`crate::jobs::CheckStaleUploads`] catches the ones whose
//! webhook never came, and scans that never finished.

use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::model::Model;
use laravel::storage;
use laravel::stream::StreamExt;
use sha2::{Digest, Sha256};

use crate::active_content::{Cleaned, Removed};
use crate::config::clamav::ClamAv;
use crate::events::document_uploaded::{DocumentRefused, DocumentScanning, DocumentUploaded};
use crate::events::logos::{LogoProcessed, LogoUploaded};
use crate::events::signatures::{SignatureProcessed, SignatureUploaded};
use crate::http::handlers::documents::documents_page;
use crate::jobs::ScanUpload;
use crate::listeners::logos::MAX_LOGO_BYTES;
use crate::listeners::signatures::MAX_SIGNATURE_BYTES;
use crate::malware::{Scan, Scanner, Verdict};
use crate::messages::Message;
use crate::models::{Document, DocumentKind, DynamicPlatformConfig, NotificationType, ScanStatus, UserLog};
use crate::notifications::{Notification, notify};
use crate::sandbox::{Inspector, Kind};
use serde_json::json;

/// Why a file whose bytes no longer match its hash is refused.
const CHANGED: &str = "changed while it was being checked";

/// How many times to retry a write when the document keeps changing underneath us.
const WRITE_ATTEMPTS: usize = 3;

/// Copies a file that arrived to a key of its own, and checks and keeps the copy: the upload link
/// goes on working until it expires, so the file under its key could be replaced after its checks.
/// Does nothing to uploads that are already settled or being scanned.
pub async fn finish(document: Document) -> laravel::Result<()> {
    if document.upload_ended.is_some()
        || document.deleted_at.is_some()
        || document.scan_status != ScanStatus::NotScanned
    {
        tracing::info!(key = document.storage_key, "Document already completed");
        return Ok(());
    }
    // It's read by its key, so the key must be in its own organization's folder.
    document.ensure_stored_in_its_folder()?;

    let (document_id, tenant_id, upload_key) = (document.id, document.tenant_id, document.storage_key.clone());
    let key = document.checked_key()?;
    storage::copy(&upload_key, &key).await?;
    let checked = check(document, &key).await;

    // The document may keep the copy even when a later step failed, so ask it rather than `checked`.
    let kept = Document::scoped(tenant_id)
        .filter(Document::id.eq(document_id) & Document::storage_key.eq(&key))
        .exists()
        .await?;
    let unused = if kept { &upload_key } else { &key };
    if let Err(error) = storage::delete(unused).await {
        tracing::warn!(key = unused, %error, "Couldn't remove an upload's unused copy");
    }

    checked
}

/// Checks the size of the copy of an upload at `key`, records its hash, and hands it to the malware
/// scanner as the document's file, or refuses a document over the size limit.
async fn check(document: Document, key: &str) -> laravel::Result<()> {
    let mut file = storage::read_stream(key).await?;
    let size_bytes = i64::try_from(file.metadata.size).map_err(|_| laravel::abort(StatusCode::PAYLOAD_TOO_LARGE))?;

    // The upload link was signed for the declared size, so storage refuses any other. A
    // different one means storage isn't checking the signature: refuse it and tell ops.
    if let Some(declared) = document.size_bytes
        && declared != size_bytes
    {
        size_mismatch_alert(&document, declared, size_bytes).await?;
        return refuse(document, "isn't the size its upload was signed for".to_string()).await;
    }
    // Checked again, in case the limit was lowered since the upload started.
    if let Some(max_bytes) = max_bytes(document.kind).await?
        && size_bytes > max_bytes
    {
        return refuse(document, format!("is larger than {} MB", max_bytes / 1024 / 1024)).await;
    }

    let mut hasher = Sha256::new();
    while let Some(chunk) = file.stream.next().await {
        hasher.update(&chunk?);
    }
    let sha256 = hex(hasher);
    tracing::debug!(
        key = document.storage_key,
        size_bytes,
        sha256,
        "Document integrity calculated"
    );

    let (document_id, tenant_id, kind) = (document.id, document.tenant_id, document.kind);

    // Without a scanner, development completes uploads unscanned; production keeps them waiting
    // for one, unusable, and the scan job tells ops why.
    let scanner = laravel::resolve::<Scanner>().await?;
    if !scanner.is_configured() && !laravel::config().app.env.is_production() {
        let (size_bytes, sha256, removed) = match inspect(&document, key, &sha256).await? {
            Inspection::Refused(reason) => return refuse(document, reason).await,
            Inspection::Passed(cleaned) => store_cleaned(key, cleaned, size_bytes, sha256).await?,
        };
        let uploader = document.created_by_user_id;
        let filename = document.original_filename.clone();
        if !complete_upload(document, key, size_bytes, sha256).await? {
            tracing::info!(key, "Document already completed");
            return Ok(());
        }
        tell_about_removed(uploader, &filename, &removed).await?;
        return announce(document_id, tenant_id, kind, key).await;
    }

    if !await_scan(document, key, size_bytes, sha256).await? {
        tracing::info!(key, "Document already being scanned");
        return Ok(());
    }
    if kind == DocumentKind::Document {
        DocumentScanning { document_id, tenant_id }.dispatch().await?;
    }
    ScanUpload { document_id }.dispatch().await?;
    Ok(())
}

/// The largest file of `kind` people may upload; signed copies are the app's own.
async fn max_bytes(kind: DocumentKind) -> laravel::Result<Option<i64>> {
    Ok(match kind {
        DocumentKind::Document => Some(DynamicPlatformConfig::max_pdf_upload_bytes().await?),
        DocumentKind::Signature => Some(MAX_SIGNATURE_BYTES),
        DocumentKind::Logo => Some(MAX_LOGO_BYTES),
        DocumentKind::Signed => None,
    })
}

async fn size_mismatch_alert(document: &Document, declared: i64, stored: i64) -> laravel::Result<()> {
    tracing::error!(
        key = document.storage_key,
        declared,
        stored,
        "Storage kept an upload of another size than signed"
    );
    crate::ops::alert(
        "upload-size-mismatch",
        &format!(
            "🚨 <b>Storage kept an upload of the wrong size</b>\n<code>{}</code>: signed for {declared} bytes, stored {stored}. Storage should refuse it; check that it verifies upload signatures.",
            crate::telegram::escape(&document.storage_key)
        ),
    )
    .await
}

/// Completes a scanned upload once the scanner found it clean and the sandbox found it's a PDF,
/// if the bytes they saw are the ones hashed on arrival. A file that changed in between is
/// refused.
pub async fn finish_scan(document: Document, scan: Scan) -> laravel::Result<()> {
    document.ensure_stored_in_its_folder()?;
    if document.sha256.as_deref() != Some(scan.sha256.as_str()) {
        return refuse(document, CHANGED.to_string()).await;
    }
    let (document_id, tenant_id, kind, key) = (
        document.id,
        document.tenant_id,
        document.kind,
        document.storage_key.clone(),
    );
    match scan.verdict {
        Verdict::Clean => {
            let size_bytes = document.size_bytes.unwrap_or_default();
            let (size_bytes, sha256, removed) = match inspect(&document, &key, &scan.sha256).await? {
                Inspection::Refused(reason) => return refuse(document, reason).await,
                Inspection::Passed(cleaned) => store_cleaned(&key, cleaned, size_bytes, scan.sha256).await?,
            };
            let uploader = document.created_by_user_id;
            let filename = document.original_filename.clone();
            if !settle_scan(document, |update| {
                update
                    .size_bytes(Some(size_bytes))
                    .sha256(Some(sha256.clone()))
                    .scan_status(ScanStatus::Clean)
                    .scan_result(None::<String>)
                    .scanned_at(Some(laravel::now()))
                    .upload_ended(Some(laravel::now()))
            })
            .await?
            {
                return Ok(());
            }
            tell_about_removed(uploader, &filename, &removed).await?;
            announce(document_id, tenant_id, kind, &key).await
        }
        Verdict::Infected(name) => quarantine(document, name).await,
    }
}

/// What the sandbox made of an upload that passed its malware scan.
enum Inspection {
    /// Why it can't be a document.
    Refused(String),
    /// It can. A document's PDF is written anew without its active content; signatures and logos
    /// stay as they came, as `None`.
    Passed(Option<Cleaned>),
}

/// Checks in the sandbox that a document is a PDF it can take, and strips its active content;
/// signatures and logos are inspected by their own listeners once they're announced. The file at
/// `key` is read again, and refused if it isn't the one hashed on arrival.
async fn inspect(document: &Document, key: &str, sha256: &str) -> laravel::Result<Inspection> {
    if document.kind != DocumentKind::Document {
        return Ok(Inspection::Passed(None));
    }

    let bytes = storage::get(key).await?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    if hex(hasher) != sha256 {
        return Ok(Inspection::Refused(CHANGED.to_string()));
    }

    let inspector = laravel::resolve::<Inspector>().await?;
    if let Some(reason) = inspector.inspect(Kind::Pdf, &bytes).await? {
        return Ok(Inspection::Refused(reason));
    }
    Ok(Inspection::Passed(Some(inspector.clean(&bytes).await?)))
}

/// Replaces the stored file with its cleaned copy, if there is one, and returns the size and hash
/// the document should have, and what was removed. Storage's webhook fires again for the key, but
/// finishing skips a document that's already being checked.
async fn store_cleaned(
    key: &str,
    cleaned: Option<Cleaned>,
    size_bytes: i64,
    sha256: String,
) -> laravel::Result<(i64, String, Vec<Removed>)> {
    let Some(cleaned) = cleaned else {
        return Ok((size_bytes, sha256, Vec::new()));
    };

    let mut hasher = Sha256::new();
    hasher.update(&cleaned.pdf);
    let (size_bytes, sha256) = (i64::try_from(cleaned.pdf.len())?, hex(hasher));
    storage::put(key, cleaned.pdf).await?;
    if !cleaned.removed.is_empty() {
        tracing::info!(key, removed = ?cleaned.removed, "Removed a PDF's active content");
    }

    Ok((size_bytes, sha256, cleaned.removed))
}

/// Tells the uploader what was taken out of their PDF, if anything.
async fn tell_about_removed(uploader: Option<uuid::Uuid>, filename: &str, removed: &[Removed]) -> laravel::Result<()> {
    let Some(user_id) = uploader.filter(|_| !removed.is_empty()) else {
        return Ok(());
    };

    let kinds: Vec<String> = removed
        .iter()
        .map(|kind| crate::i18n::translate(crate::i18n::current(), kind.describe(), &[]))
        .collect();
    let list = match kinds.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => crate::tr!("documents.listAnd", rest = rest.join(", "), last = last),
        None => return Ok(()),
    };
    Message::info(crate::tr!(
        "documents.weRemovedFromSo",
        list = list,
        filename = filename
    ))
    .title(crate::tr!("documents.pdfMadeSafe"))
    .send_to(user_id)
    .await
}

fn hex(hasher: Sha256) -> String {
    hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The scanner couldn't answer after every retry: the upload stays hidden, marked `failed`, and the
/// sweep tries it again later. The uploader hears it's delayed.
pub async fn scan_failed(document: Document, error: &str) -> laravel::Result<()> {
    let (user_id, filename) = (document.created_by_user_id, document.original_filename.clone());
    let error = error.chars().take(500).collect::<String>();
    if !settle_scan(document, |update| {
        update
            .scan_status(ScanStatus::Failed)
            .scan_result(Some(error.clone()))
            .scanned_at(Some(laravel::now()))
    })
    .await?
    {
        return Ok(());
    }

    if let Some(user_id) = user_id {
        Message::warning(crate::tr!("documents.couldntBeCheckedFor", filename = filename))
            .title(crate::tr!("documents.uploadDelayed"))
            .send_to(user_id)
            .await?;
    }

    Ok(())
}

/// Moves an infected file under `quarantine/`, deletes its document, and tells the uploader and
/// ops. [`crate::jobs::PurgeQuarantine`] deletes the file after the retention period.
async fn quarantine(document: Document, malware: String) -> laravel::Result<()> {
    tracing::warn!(document_id = %document.id, malware, "Malware found in an upload");
    let (key, quarantine_key) = (document.storage_key.clone(), document.quarantine_key());
    let (document_id, tenant_id, kind, user_id, filename) = (
        document.id,
        document.tenant_id,
        document.kind,
        document.created_by_user_id,
        document.original_filename.clone(),
    );

    // Recorded first: once deleted, the document is never served, even if moving the file fails.
    if !settle_scan(document, |update| {
        update
            .scan_status(ScanStatus::Infected)
            .scan_result(Some(malware.clone()))
            .scanned_at(Some(laravel::now()))
            .quarantined_at(Some(laravel::now()))
            .deleted_at(Some(laravel::now()))
    })
    .await?
    {
        return Ok(());
    }
    storage::move_to(&key, &quarantine_key).await?;

    if let Some(user_id) = user_id {
        UserLog::record(
            user_id,
            Some(tenant_id),
            None,
            "upload.infected",
            Some(json!({ "file": filename, "malware": malware })),
        )
        .await?;
        notify(
            tenant_id,
            &[user_id],
            Notification {
                r#type: NotificationType::UploadFailed,
                title: crate::text!("notifications.wasRefused2", filename = filename),
                body: crate::text!(
                    "notifications.theVirusCheckFound",
                    malware = malware,
                    filename = filename
                ),
                path: (kind == DocumentKind::Document).then(documents_page::path),
            },
        )
        .await?;
    }
    let why = crate::tr!("documents.virusFoundNotSaved", malware = malware);
    turned_away(document_id, tenant_id, kind, user_id, why).await?;

    let days = laravel::config().section::<ClamAv>().quarantine_retention_days;
    crate::ops::alert(
        &format!("malware:{document_id}"),
        &format!(
            "🦠 <b>Malware found in an upload</b>\n<code>{}</code> in <code>{}</code>\nOrganization <code>{tenant_id}</code>, document <code>{document_id}</code>. Kept at <code>{}</code> for {days} days.",
            crate::telegram::escape(&malware),
            crate::telegram::escape(&filename),
            crate::telegram::escape(&quarantine_key),
        ),
    )
    .await
}

/// Tells whoever is waiting that the upload is ready.
async fn announce(
    document_id: uuid::Uuid,
    tenant_id: uuid::Uuid,
    kind: DocumentKind,
    key: &str,
) -> laravel::Result<()> {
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
        Message::error(crate::tr!(
            "documents.soItWasntUploaded",
            filename = document.original_filename,
            reason = crate::i18n::refusal(crate::i18n::current(), &reason)
        ))
        .title(crate::tr!("documents.uploadRefused"))
        .send_to(user_id)
        .await?;
    }

    let why = crate::tr!(
        "documents.itWasntSaved",
        reason = crate::i18n::refusal(crate::i18n::current(), &reason)
    );
    turned_away(
        document.id,
        document.tenant_id,
        document.kind,
        document.created_by_user_id,
        why,
    )
    .await
}

/// Tells the page waiting on an upload that it was turned away: document lists drop it, and the
/// signature or logo form stops waiting.
async fn turned_away(
    document_id: uuid::Uuid,
    tenant_id: uuid::Uuid,
    kind: DocumentKind,
    user_id: Option<uuid::Uuid>,
    reason: String,
) -> laravel::Result<()> {
    match (kind, user_id) {
        (DocumentKind::Document, _) => DocumentRefused { document_id, tenant_id }.dispatch().await,
        (DocumentKind::Signature, Some(user_id)) => {
            SignatureProcessed {
                user_id,
                saved: false,
                reason: Some(reason),
            }
            .dispatch()
            .await
        }
        (DocumentKind::Logo, Some(user_id)) => {
            LogoProcessed {
                user_id,
                saved: false,
                reason: Some(reason),
            }
            .dispatch()
            .await
        }
        _ => Ok(()),
    }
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
                title: crate::text!("notifications.wasntUploaded2", filename = document.original_filename),
                body: crate::text!("notifications.theUploadOfNever", filename = document.original_filename),
                path: (document.kind == DocumentKind::Document).then(documents_page::path),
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

/// Records the checked copy's key, size and hash, and marks the upload complete. Returns `false` if another
/// delivery of the webhook already completed it, or the document no longer exists.
///
/// The write is a compare-and-swap on the document's version, so a duplicate webhook can't
/// complete the upload twice. If something else changed the document between loading it and
/// writing (a rename, say), the write misses. Reload and try again, unless the fresh copy shows
/// the upload already completed.
pub async fn complete_upload(
    mut document: Document,
    key: &str,
    size_bytes: i64,
    sha256: String,
) -> laravel::Result<bool> {
    for _ in 0..WRITE_ATTEMPTS {
        let changed = document
            .versioned_update()
            .storage_key(key.to_string())
            .size_bytes(Some(size_bytes))
            .sha256(Some(sha256.clone()))
            .upload_ended(Some(laravel::now()))
            .await?;

        if changed > 0 {
            return Ok(true);
        }

        let Some(fresh) = Document::scoped(document.tenant_id).find(document.id).await? else {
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

/// Records the checked copy's key, size and hash and marks the upload waiting for its scan. Returns `false`
/// if it was settled or handed to the scanner meanwhile. Retries when a rename lands in between.
async fn await_scan(mut document: Document, key: &str, size_bytes: i64, sha256: String) -> laravel::Result<bool> {
    for _ in 0..WRITE_ATTEMPTS {
        let changed = document
            .versioned_update()
            .storage_key(key.to_string())
            .size_bytes(Some(size_bytes))
            .sha256(Some(sha256.clone()))
            .scan_status(ScanStatus::Pending)
            .await?;
        if changed > 0 {
            return Ok(true);
        }

        match Document::scoped(document.tenant_id).find(document.id).await? {
            Some(fresh)
                if fresh.deleted_at.is_none()
                    && fresh.upload_ended.is_none()
                    && fresh.scan_status == ScanStatus::NotScanned =>
            {
                document = fresh;
            }
            _ => return Ok(false),
        }
    }

    laravel::abort!(StatusCode::CONFLICT);
}

/// Writes a scan's outcome, while the document still waits for one. Returns `false` if another
/// scan settled it meanwhile. Retries when a rename lands in between.
async fn settle_scan(
    mut document: Document,
    outcome: impl Fn(<Document as Model>::MassUpdate) -> <Document as Model>::MassUpdate,
) -> laravel::Result<bool> {
    for _ in 0..WRITE_ATTEMPTS {
        if outcome(document.versioned_update()).await? > 0 {
            return Ok(true);
        }

        match Document::scoped(document.tenant_id).find(document.id).await? {
            Some(fresh) if fresh.deleted_at.is_none() && fresh.scan_status.awaits_scan() => document = fresh,
            _ => return Ok(false),
        }
    }

    laravel::abort!(StatusCode::CONFLICT);
}

/// Soft-deletes an upload that hasn't finished. A rename can land in between, so it reloads and
/// tries again; returns `None` when the upload was settled meanwhile.
async fn delete_unfinished(mut document: Document) -> laravel::Result<Option<Document>> {
    for _ in 0..WRITE_ATTEMPTS {
        if document.versioned_update().deleted_at(Some(laravel::now())).await? > 0 {
            return Ok(Some(document));
        }

        match Document::scoped(document.tenant_id).find(document.id).await? {
            Some(fresh) if fresh.deleted_at.is_none() && fresh.upload_ended.is_none() => document = fresh,
            _ => return Ok(None),
        }
    }

    laravel::abort!(StatusCode::CONFLICT);
}
