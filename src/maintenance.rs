//! Daily checks that storage and the database agree, and that every approved workflow got its
//! signed copy, plus moving files from before each organization had its own folder.

use std::collections::HashSet;
use std::time::{Duration, SystemTime};

use laravel::storage;
use laravel::stream::TryStreamExt;

use crate::models::{Document, DocumentWorkflow, DocumentWorkflowSigningAttempt, Tenant};
use crate::ops;

/// Files this new may still be getting their row: signing stores its file just before it.
const SETTLING: Duration = Duration::from_secs(60 * 60);

/// Signed copies are looked for this long after approval: the queue usually takes a minute.
pub const SIGNED_COPY_GRACE_MINUTES: i64 = 15;

/// Where storage and the documents table disagree.
#[derive(Debug, Default)]
pub struct StorageAudit {
    /// Files under `documents/` that no document points at.
    pub unknown_files: Vec<String>,
    /// Uploaded documents, not deleted, whose file is gone.
    pub missing_files: Vec<Document>,
    pub files_checked: usize,
    pub documents_checked: usize,
}

impl StorageAudit {
    pub fn is_clean(&self) -> bool {
        self.unknown_files.is_empty() && self.missing_files.is_empty()
    }
}

/// Compares every file under `documents/` with the documents table.
pub async fn audit_storage() -> laravel::Result<StorageAudit> {
    let files: Vec<String> = storage::all_files("documents")?.try_collect().await?;
    let documents = Document::query().get().await?;
    let keys: HashSet<&str> = documents.iter().map(|document| document.storage_key.as_str()).collect();
    let stored: HashSet<&str> = files.iter().map(String::as_str).collect();

    // The app's clock rather than the system's, so tests can move it.
    let now = SystemTime::try_from(laravel::now()).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let mut unknown_files = Vec::new();
    for file in files.iter().filter(|file| !keys.contains(file.as_str())) {
        let settled = storage::last_modified(file)
            .await?
            .and_then(|modified| now.duration_since(modified).ok())
            .is_none_or(|age| age >= SETTLING);
        if settled {
            unknown_files.push(file.clone());
        }
    }

    let documents_checked = documents.len();
    let missing_files = documents
        .into_iter()
        .filter(|document| {
            document.upload_ended.is_some()
                && document.deleted_at.is_none()
                && !stored.contains(document.storage_key.as_str())
        })
        .collect();

    Ok(StorageAudit {
        unknown_files,
        missing_files,
        files_checked: files.len(),
        documents_checked,
    })
}

/// Tells the ops group what [`audit_storage`] found, if anything.
pub async fn alert_storage(audit: &StorageAudit) -> laravel::Result<()> {
    if audit.is_clean() {
        return Ok(());
    }

    ops::alert(
        "storage-audit",
        &format!(
            "🚨 <b>Storage and the documents table disagree</b>\n{} file(s) with no document, {} document(s) with no file. See <code>storage:audit</code> on the server.",
            audit.unknown_files.len(),
            audit.missing_files.len()
        ),
    )
    .await
}

/// An approved workflow without its signed copy, and whether making it was given up on.
pub struct MissingSignedCopy {
    pub workflow: DocumentWorkflow,
    pub gave_up: bool,
}

/// Approved workflows still without a signed copy [`SIGNED_COPY_GRACE_MINUTES`] after approval.
pub async fn missing_signed_copies() -> laravel::Result<Vec<MissingSignedCopy>> {
    let mut missing = Vec::new();
    for workflow in ops::missing_signed_copies(SIGNED_COPY_GRACE_MINUTES).await? {
        let gave_up = DocumentWorkflowSigningAttempt::gave_up_at(&workflow).await?.is_some();
        missing.push(MissingSignedCopy { workflow, gave_up });
    }

    Ok(missing)
}

/// Tells the ops group how many approved workflows lack their signed copy, if any.
pub async fn alert_signed_copies(missing: &[MissingSignedCopy]) -> laravel::Result<()> {
    if missing.is_empty() {
        return Ok(());
    }

    let gave_up = missing.iter().filter(|copy| copy.gave_up).count();
    ops::alert(
        "signed-copies-daily",
        &format!(
            "🚨 <b>{} approved workflow(s) have no signed copy</b> ({gave_up} given up on). See <code>signing:check</code> on the server; <code>signing:check --retry</code> tries each again.",
            missing.len()
        ),
    )
    .await
}

/// How moving files into their organization's folder went.
#[derive(Debug, Default)]
pub struct Organized {
    pub moved: usize,
    pub already_there: usize,
    /// Documents whose file was in neither place; their key is left as it was.
    pub missing: Vec<Document>,
}

/// Moves every document's file into its organization's folder, `documents/<tenant id>/`, and
/// points the document at it. Safe to run again: files already there are left alone.
pub async fn organize_storage(dry_run: bool) -> laravel::Result<Organized> {
    let mut organized = Organized::default();

    for document in Document::query().get().await? {
        let folder = Document::storage_folder(document.tenant_id);
        if document.storage_key.starts_with(&folder) {
            organized.already_there += 1;
            continue;
        }

        let name = document
            .storage_key
            .strip_prefix("documents/")
            .unwrap_or(&document.storage_key);
        let key = Document::storage_key_for(document.tenant_id, name)?;

        let source_exists = storage::exists(&document.storage_key).await?;
        if !source_exists && !storage::exists(&key).await? {
            organized.missing.push(document);
            continue;
        }
        if !dry_run {
            if source_exists {
                storage::move_to(&document.storage_key, &key).await?;
            }
            // Changed meanwhile, its file already moved: a later run points it at the file.
            document.versioned_update().storage_key(key).await?;
        }
        organized.moved += 1;
    }

    Ok(organized)
}

/// The organization's name, for listing a document or workflow.
pub async fn organization_name(tenant_id: laravel::db::sqlx::types::uuid::Uuid) -> laravel::Result<String> {
    Ok(Tenant::find(tenant_id)
        .await?
        .map(|tenant| tenant.name)
        .unwrap_or_else(|| tenant_id.to_string()))
}
