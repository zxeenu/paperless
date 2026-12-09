use laravel::console::{Console, command};

use crate::maintenance::{self, organization_name};
use crate::models::SigningSource;
use crate::signing::{self, Trigger};

/// Checks that every file under `documents/` in storage belongs to a document, and that every
/// uploaded document's file is there. Runs daily, telling the ops group when they disagree.
/// Changes nothing.
#[command("storage:audit")]
async fn storage_audit(
    /// Also tell the ops group what was found.
    #[arg(long)]
    alert: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let audit = maintenance::audit_storage().await?;
    console.info(format!(
        "Checked {} files and {} documents.",
        audit.files_checked, audit.documents_checked
    ));

    for file in &audit.unknown_files {
        console.warn(format!("No document for {file}"));
    }
    for document in &audit.missing_files {
        console.warn(format!(
            "No file for document {} ({}, {}): {}",
            document.id,
            document.original_filename,
            organization_name(document.tenant_id).await?,
            document.storage_key
        ));
    }
    if alert {
        maintenance::alert_storage(&audit).await?;
    }

    if audit.is_clean() {
        console.success("Storage and the documents table agree.");
        Ok(0)
    } else {
        console.error(format!(
            "{} file(s) with no document, {} document(s) with no file.",
            audit.unknown_files.len(),
            audit.missing_files.len()
        ));
        Ok(1)
    }
}

/// Checks that every approved workflow has its signed copy. Runs daily, telling the ops group
/// about any that don't; `--retry` tries each one again now.
#[command("signing:check")]
async fn signing_check(
    /// Try to make each missing signed copy now.
    #[arg(long)]
    retry: bool,
    /// Also tell the ops group what was found.
    #[arg(long)]
    alert: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let missing = maintenance::missing_signed_copies().await?;
    let mut still_missing = 0;

    for copy in &missing {
        let workflow = &copy.workflow;
        let label = format!(
            "{} ({}, {})",
            workflow.name,
            organization_name(workflow.tenant_id).await?,
            workflow.id
        );
        if retry {
            let trigger = Trigger {
                source: SigningSource::Check,
                attempt: 1,
                will_retry: false,
                requested_by: None,
            };
            match signing::attempt(workflow.id, trigger).await {
                Ok(()) => {
                    console.info(format!("Made the signed copy of {label}"));
                    continue;
                }
                Err(error) => console.warn(format!("Still no signed copy of {label}: {error}")),
            }
        } else {
            let state = if copy.gave_up {
                "given up on"
            } else {
                "not attempted or still trying"
            };
            console.warn(format!("No signed copy of {label}: {state}"));
        }
        still_missing += 1;
    }
    if alert {
        maintenance::alert_signed_copies(&missing).await?;
    }

    if still_missing == 0 {
        console.success("Every approved workflow has its signed copy.");
        Ok(0)
    } else {
        console.error(format!("{still_missing} approved workflow(s) have no signed copy."));
        Ok(1)
    }
}

/// Moves documents' files from before each organization had its own folder into
/// `documents/<organization id>/`, and points the documents at them. Safe to run again.
#[command("storage:organize")]
async fn storage_organize(
    /// Only say what would move.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let organized = maintenance::organize_storage(dry_run).await?;
    let verb = if dry_run { "Would move" } else { "Moved" };
    console.info(format!(
        "{verb} {} file(s); {} already in their organization's folder.",
        organized.moved, organized.already_there
    ));

    for document in &organized.missing {
        console.warn(format!(
            "No file for document {} ({}): {}",
            document.id, document.original_filename, document.storage_key
        ));
    }

    Ok(if organized.missing.is_empty() { 0 } else { 1 })
}
