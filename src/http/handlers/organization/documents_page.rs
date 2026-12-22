use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use super::{Owner, owner_options};
use crate::http::handlers::documents::documents_page::{DocumentWorkflowCounts, workflow_counts_by_document};
use crate::models::{Document, DocumentKind, DocumentPolicy, DynamicTenantConfig, PermissionName, User};
use crate::tenancy::CurrentTenant;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationDocumentsQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Matches the document's filename.
    #[default]
    #[validate(max_length(100))]
    pub search: String,
    /// Only documents this member uploaded.
    pub owner: Option<uuid::Uuid>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationDocumentsPageProps {
    pub title: String,
    pub documents: Vec<OrganizationDocumentItem>,
    pub owners: Vec<Owner>,
    pub filters: OrganizationDocumentsQuery,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationDocumentItem {
    pub id: uuid::Uuid,
    pub original_filename: String,
    pub size_bytes: Option<i64>,
    /// Who uploaded it; `None` if the upload has no recorded uploader.
    pub owner: Option<Owner>,
    pub uploaded_at: String,
    /// Whether the upload finished.
    pub uploaded: bool,
    pub workflow_counts: DocumentWorkflowCounts,
    pub can: OrganizationDocumentAbilities,
}

/// What the viewer may do with the document, from the policies its actions are authorized by.
#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationDocumentAbilities {
    /// `DocumentPolicy::download`.
    pub download: bool,
}

/// Every document in the organization, newest first, with who uploaded it.
#[get(
    path = "/organization/documents",
    group = Web,
    props = OrganizationDocumentsPageProps,
    query = OrganizationDocumentsQuery
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    Query(filters): Query<OrganizationDocumentsQuery>,
) -> laravel::Result<Page> {
    user.authorize(DocumentPolicy::view_any, ()).await?;

    let search = filters.search.trim();

    let paginator = Document::scoped(tenant.id)
        .filter(
            Document::kind.eq(DocumentKind::Document)
                & Document::deactivated_at.is_null()
                & Document::deleted_at.is_null(),
        )
        .filter((!search.is_empty()).then(|| Document::original_filename.contains(search)))
        .filter(filters.owner.map(|owner| Document::created_by_user_id.eq(Some(owner))))
        .with(Document::created_by_user)
        .order_by(Document::upload_started.desc())
        .order_by(Document::id.desc())
        .paginate(DynamicTenantConfig::documents_per_page(tenant.id).await?)
        .await?;

    let current_page = paginator.current_page();
    let last_page = paginator.last_page();
    let per_page = paginator.per_page();
    let total = paginator.total();
    let page_documents = paginator.into_items();

    let document_ids: Vec<uuid::Uuid> = page_documents.iter().map(|document| document.id).collect();
    let mut workflow_counts = workflow_counts_by_document(tenant.id, &document_ids).await?;

    let downloads_any = user
        .has_permission(tenant.id, PermissionName::DownloadAnyDocument)
        .await?;
    let mut documents = Vec::new();
    for document in &page_documents {
        documents.push(OrganizationDocumentItem {
            id: document.id,
            original_filename: document.original_filename.clone(),
            size_bytes: document.size_bytes,
            owner: document.created_by_user.as_ref().map(Owner::from),
            uploaded_at: document
                .upload_ended
                .as_ref()
                .unwrap_or(&document.upload_started)
                .to_string(),
            uploaded: document.upload_ended.is_some(),
            workflow_counts: workflow_counts.remove(&document.id).unwrap_or_default(),
            can: OrganizationDocumentAbilities {
                download: downloads_any || user.can(DocumentPolicy::download, document).await?,
            },
        });
    }

    Ok(inertia::render(
        "Organization/Documents",
        OrganizationDocumentsPageProps {
            title: "Organization documents".to_string(),
            documents,
            owners: owner_options(tenant.id).await?,
            filters,
            current_page,
            last_page,
            per_page,
            total,
        },
    ))
}
