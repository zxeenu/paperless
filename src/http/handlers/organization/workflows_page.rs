use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use super::{Owner, owner_options};
use crate::http::handlers::workflows::workflows_page::{
    WorkflowListItem, WorkflowSort, WorkflowStatusCounts, list_items, sorted, status_counts, with_list_details,
};
use crate::models::{
    Document, DocumentKind, DocumentWorkflow, DocumentWorkflowPolicy, DocumentWorkflowReminder, User, WorkflowStatus,
};
use crate::tenancy::CurrentTenant;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationWorkflowsQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    pub status: Option<WorkflowStatus>,
    /// Matches the workflow's name or its document's filename.
    #[default]
    #[validate(max_length(100))]
    pub search: String,
    /// Only workflows this member started.
    pub owner: Option<uuid::Uuid>,
    /// Only running workflows with a signatory past their deadline.
    #[default]
    pub overdue: bool,
    #[default]
    pub sort: WorkflowSort,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationWorkflowsPageProps {
    pub title: String,
    pub workflows: Vec<OrganizationWorkflowItem>,
    /// Every workflow in the organization by status, ignoring the other filters.
    pub status_counts: WorkflowStatusCounts,
    /// How many workflows in the organization are overdue, ignoring the other filters.
    pub overdue_count: u64,
    pub owners: Vec<Owner>,
    pub filters: OrganizationWorkflowsQuery,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationWorkflowItem {
    #[serde(flatten)]
    pub workflow: WorkflowListItem,
    /// Who started it, with their email so admins can reach them.
    pub owner: Owner,
}

/// Every workflow in the organization, newest first, with who started it.
#[get(
    path = "/organization/workflows",
    group = Web,
    props = OrganizationWorkflowsPageProps,
    query = OrganizationWorkflowsQuery
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    Query(filters): Query<OrganizationWorkflowsQuery>,
) -> laravel::Result<Page> {
    user.authorize(DocumentWorkflowPolicy::view_any, ()).await?;

    let search = filters.search.trim();

    let matching_documents: Option<Vec<uuid::Uuid>> = if search.is_empty() {
        None
    } else {
        Some(
            Document::scoped(tenant.id)
                .filter(Document::kind.eq(DocumentKind::Document) & Document::original_filename.contains(search))
                .pluck(Document::id)
                .await?,
        )
    };
    // A pasted workflow or document ID finds it too, as shared from the approvals page.
    let pasted_id: Vec<uuid::Uuid> = uuid::Uuid::parse_str(search).into_iter().collect();

    let overdue = DocumentWorkflowReminder::overdue_workflow_ids(tenant.id).await?;

    let visible = DocumentWorkflow::scoped(tenant.id)
        .filter(DocumentWorkflow::deleted_at.is_null())
        .filter(filters.status.map(|status| DocumentWorkflow::status.eq(status)))
        .filter(filters.overdue.then(|| DocumentWorkflow::id.is_in(&overdue)))
        .filter(
            filters
                .owner
                .map(|owner| DocumentWorkflow::created_by_user_id.eq(owner)),
        )
        .filter(matching_documents.as_ref().map(|document_ids| {
            DocumentWorkflow::name.contains(search)
                | DocumentWorkflow::original_document_id.is_in(document_ids)
                | DocumentWorkflow::original_document_id.is_in(&pasted_id)
                | DocumentWorkflow::id.is_in(&pasted_id)
        }));

    let paginator = sorted(with_list_details(visible), filters.sort).paginate(25).await?;

    let current_page = paginator.current_page();
    let last_page = paginator.last_page();
    let per_page = paginator.per_page();
    let total = paginator.total();

    let page = paginator.into_items();
    let workflows = list_items(&user, &page)
        .await?
        .into_iter()
        .zip(&page)
        .map(|(item, workflow)| OrganizationWorkflowItem {
            workflow: item,
            owner: Owner::from(&*workflow.created_by_user),
        })
        .collect();

    Ok(inertia::render(
        "Organization/Workflows",
        OrganizationWorkflowsPageProps {
            title: "Organization workflows".to_string(),
            workflows,
            status_counts: status_counts(tenant.id, None).await?,
            overdue_count: overdue.len() as u64,
            owners: owner_options(tenant.id).await?,
            filters,
            current_page,
            last_page,
            per_page,
            total,
        },
    ))
}
