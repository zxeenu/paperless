//! How much of what its plan allows an organization is using.

use laravel::db::sqlx::types::uuid;
use laravel::time::{Dates as _, ToSpan};

use crate::models::{
    Document, DocumentKind, DocumentWorkflow, Subscription, TenantUser, UserCreationRequest, WorkflowType,
};

/// How long an unfinished upload holds room for itself.
const HOLD_UPLOADS_FOR_HOURS: i64 = 1;

/// What an organization uses now, against its term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    /// Members, and invitations still open, which each hold a seat.
    pub seats: i64,
    /// Every stored file: documents, signed copies, signatures and logos, leaving out unfinished
    /// uploads and quarantined files.
    pub storage_bytes: i64,
    /// Workflows of each type started this term.
    pub workflows: Vec<(WorkflowType, i64)>,
    /// Documents uploaded this term. Measured, never limited.
    pub uploads: i64,
    /// Documents the organization has. Measured, never limited.
    pub documents: i64,
}

/// The organization's members.
pub async fn members(tenant_id: uuid::Uuid) -> laravel::Result<i64> {
    Ok(TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id))
        .count()
        .await? as i64)
}

/// Bytes stored: documents, signed copies, signatures and logos that finished uploading, leaving
/// out deleted, quarantined and refused files, and payment slips, which are billing's own.
pub async fn storage_bytes(tenant_id: uuid::Uuid) -> laravel::Result<i64> {
    let stored: Option<i64> = Document::scoped(tenant_id)
        .filter(
            Document::size_bytes.is_not_null()
                & Document::upload_ended.is_not_null()
                & Document::deleted_at.is_null()
                & Document::quarantined_at.is_null()
                & Document::kind.ne(DocumentKind::PaymentSlip),
        )
        .sum(Document::size_bytes)
        .await?;

    Ok(stored.unwrap_or(0))
}

/// Bytes held for uploads still on their way: their declared size, for an hour after they
/// started, so uploads started together can't each fit alone and go over together.
pub async fn held_bytes(tenant_id: uuid::Uuid) -> laravel::Result<i64> {
    let since = laravel::now().minus(HOLD_UPLOADS_FOR_HOURS.hours()).timestamp();
    let held: Option<i64> = Document::scoped(tenant_id)
        .filter(
            Document::size_bytes.is_not_null()
                & Document::upload_ended.is_null()
                & Document::deleted_at.is_null()
                & Document::upload_started.ge(since)
                & Document::kind.ne(DocumentKind::PaymentSlip),
        )
        .sum(Document::size_bytes)
        .await?;

    Ok(held.unwrap_or(0))
}

/// Workflows of `kind` started this term.
pub async fn workflows_started(tenant_id: uuid::Uuid, term: &Subscription, kind: WorkflowType) -> laravel::Result<i64> {
    Ok(DocumentWorkflow::scoped(tenant_id)
        .filter(DocumentWorkflow::r#type.eq(kind) & DocumentWorkflow::started_at.ge(term.starts_at))
        .count()
        .await? as i64)
}

/// Seats taken: members, and invitations still open, which each hold one.
pub async fn seats(tenant_id: uuid::Uuid) -> laravel::Result<i64> {
    let invitations = UserCreationRequest::scoped(tenant_id)
        .filter(UserCreationRequest::open())
        .count()
        .await?;

    Ok(members(tenant_id).await? + invitations as i64)
}

pub async fn usage(tenant_id: uuid::Uuid, term: &Subscription) -> laravel::Result<Usage> {
    let mut workflows = Vec::new();
    for kind in WorkflowType::ALL {
        workflows.push((kind, workflows_started(tenant_id, term, kind).await?));
    }

    let uploads = Document::scoped(tenant_id)
        .filter(Document::kind.eq(DocumentKind::Document) & Document::created_at.ge(term.starts_at))
        .count()
        .await?;
    let documents = Document::scoped(tenant_id)
        .filter(Document::kind.eq(DocumentKind::Document) & Document::deleted_at.is_null())
        .count()
        .await?;

    Ok(Usage {
        seats: seats(tenant_id).await?,
        storage_bytes: storage_bytes(tenant_id).await?,
        workflows,
        uploads: uploads as i64,
        documents: documents as i64,
    })
}

/// A size as people read it, such as `512 MB` or `1.5 GB`, like the pages' `formatBytes`.
pub fn readable_bytes(bytes: i64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes.max(0) as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    let rounded = (size * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0} {}", UNITS[unit])
    } else {
        format!("{rounded:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::readable_bytes;

    #[test]
    fn sizes_read_as_the_pages_show_them() {
        assert_eq!(readable_bytes(512), "512 B");
        assert_eq!(readable_bytes(10 * 1024 * 1024 * 1024), "10 GB");
        assert_eq!(readable_bytes(1536 * 1024 * 1024), "1.5 GB");
    }
}
