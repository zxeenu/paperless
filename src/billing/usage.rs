//! How much of what its plan allows an organization is using.

use laravel::db::sqlx::types::uuid;

use crate::models::{
    Document, DocumentKind, DocumentWorkflow, Subscription, TenantUser, UserCreationRequest, WorkflowType,
};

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

/// Seats taken: members, and invitations still open, which each hold one.
pub async fn seats(tenant_id: uuid::Uuid) -> laravel::Result<i64> {
    let invitations = UserCreationRequest::scoped(tenant_id)
        .filter(UserCreationRequest::open())
        .count()
        .await?;

    Ok(members(tenant_id).await? + invitations as i64)
}

pub async fn usage(tenant_id: uuid::Uuid, term: &Subscription) -> laravel::Result<Usage> {
    let storage_bytes: Option<i64> = Document::scoped(tenant_id)
        .filter(
            Document::size_bytes.is_not_null()
                & Document::upload_ended.is_not_null()
                & Document::quarantined_at.is_null()
                // Billing's own files.
                & Document::kind.ne(DocumentKind::PaymentSlip),
        )
        .sum(Document::size_bytes)
        .await?;

    let mut workflows = Vec::new();
    for kind in WorkflowType::ALL {
        let started = DocumentWorkflow::scoped(tenant_id)
            .filter(DocumentWorkflow::r#type.eq(kind) & DocumentWorkflow::started_at.ge(term.starts_at))
            .count()
            .await?;
        workflows.push((kind, started as i64));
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
        storage_bytes: storage_bytes.unwrap_or(0),
        workflows,
        uploads: uploads as i64,
        documents: documents as i64,
    })
}
