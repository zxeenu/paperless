use std::collections::HashMap;

use laravel::Enum;
use laravel::auth::{Authenticated, Authorizable};
use laravel::db::{self, col, sqlx::types::uuid};
use laravel::http::Query;
use laravel::inertia::{self, Page};
use laravel::model::Relation as _;
use laravel::time::Timestamp;
use route_macros::get;
use serde::{Deserialize, Serialize};

use super::fields_update_action::may_place_new_boxes;
use crate::models::{
    Document, DocumentKind, DocumentPolicy, DocumentWorkflow, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, DocumentWorkflowPolicy, DocumentWorkflowReminder, ParticipantStatus, User,
    WorkflowAction, WorkflowStatus, WorkflowType,
};
use crate::tenancy::CurrentTenant;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowsQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    pub status: Option<WorkflowStatus>,
    /// Matches the workflow's name or its document's filename.
    #[default]
    #[validate(max_length(100))]
    pub search: String,
    /// Only running workflows with a signatory past their deadline.
    #[default]
    pub overdue: bool,
    #[default]
    pub sort: WorkflowSort,
}

/// The order of a workflow list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowSort {
    /// Newest first.
    #[default]
    Newest,
    /// Running workflows by their soonest deadline, overdue first; then the rest, newest first.
    Deadline,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowsPageProps {
    pub title: String,
    pub workflows: Vec<WorkflowListItem>,
    pub status_counts: WorkflowStatusCounts,
    /// How many of the user's workflows are overdue, ignoring the other filters.
    pub overdue_count: u64,
    pub filters: WorkflowsQuery,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowListItem {
    pub id: uuid::Uuid,
    pub name: String,
    pub r#type: WorkflowType,
    pub status: WorkflowStatus,
    pub document: WorkflowListDocument,
    pub created_by: WorkflowListUser,

    pub current_level: Option<i16>,
    /// The active level's name, while one is active.
    pub current_level_name: Option<String>,
    pub level_count: u64,
    pub signatory_count: u64,
    pub approved_count: u64,

    pub created_at: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    /// While it runs, the soonest deadline of a signatory still to decide in the current level;
    /// `None` when the level has no time to sign.
    pub deadline_at: Option<String>,

    /// Whether its signed copy, with every signature stamped in, has been made.
    pub signed: bool,

    pub can: WorkflowAbilities,
}

/// What the viewer may do with the workflow, from the policies its actions are authorized by.
#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowAbilities {
    /// Change it, place its signature boxes and start it: `DocumentWorkflowPolicy::update`, while
    /// its status allows editing (a draft).
    pub update: bool,
    /// Discard it: `DocumentWorkflowPolicy::discard`, while its status allows that (a draft).
    pub discard: bool,
    /// Download its document: `DocumentPolicy::download`.
    pub download: bool,
    /// Place the boxes of signatories added since it started, while one of them is still to
    /// decide: its creator, or whoever may change its signatories (`may_place_new_boxes`).
    pub place_new_boxes: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowListDocument {
    pub id: uuid::Uuid,
    pub original_filename: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowListUser {
    pub id: uuid::Uuid,
    pub name: String,
}

/// How many of the user's workflows are in each status, ignoring the other filters.
#[derive(Serialize, schemars::JsonSchema, Default)]
pub struct WorkflowStatusCounts {
    pub draft: u64,
    pub pending: u64,
    pub recall_pending: u64,
    pub approved: u64,
    pub rejected: u64,
    pub recalled: u64,
    pub cancelled: u64,
}

/// The workflows the user started or takes part in, newest first.
#[get(path = "/workflows", group = Web, props = WorkflowsPageProps, query = WorkflowsQuery)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    Query(filters): Query<WorkflowsQuery>,
) -> laravel::Result<Page> {
    let participating = participating_workflow_ids(tenant.id, user.id).await?;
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

    let involved = DocumentWorkflow::scoped(tenant.id)
        .filter(DocumentWorkflow::deleted_at.is_null())
        .filter(DocumentWorkflow::created_by_user_id.eq(user.id) | DocumentWorkflow::id.is_in(&participating));
    let overdue = DocumentWorkflowReminder::overdue_workflow_ids(tenant.id).await?;
    let overdue_count = involved
        .clone()
        .filter(DocumentWorkflow::id.is_in(&overdue))
        .count()
        .await?;

    let visible = involved
        .filter(filters.status.map(|status| DocumentWorkflow::status.eq(status)))
        .filter(filters.overdue.then(|| DocumentWorkflow::id.is_in(&overdue)))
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

    let workflows = list_items(&user, &paginator.into_items()).await?;

    Ok(inertia::render(
        "Workflows/Index",
        WorkflowsPageProps {
            title: "Workflows".to_string(),
            workflows,
            status_counts: status_counts(tenant.id, Some((user.id, &participating))).await?,
            overdue_count,
            filters,
            current_page,
            last_page,
            per_page,
            total,
        },
    ))
}

/// Orders a workflow list. By deadline, the soonest deadline that still stands of a running
/// workflow (as `list_item`'s `deadline_at`), with those that have none after, since SQLite and
/// Postgres put nulls at opposite ends.
pub(crate) fn sorted(workflows: db::Builder<DocumentWorkflow>, sort: WorkflowSort) -> db::Builder<DocumentWorkflow> {
    let workflows = match sort {
        WorkflowSort::Newest => workflows,
        WorkflowSort::Deadline => {
            let pending = "pending";
            workflows
                .order_by(db::raw!(
                    "(select min(r.deadline_at) from document_workflow_reminders r where r.document_workflow_id = document_workflows.id and r.cancelled_at is null and document_workflows.status = {pending}) is null"
                ))
                .order_by(db::raw!(
                    "(select min(r.deadline_at) from document_workflow_reminders r where r.document_workflow_id = document_workflows.id and r.cancelled_at is null and document_workflows.status = {pending})"
                ))
        }
    };

    workflows
        .order_by(DocumentWorkflow::created_at.desc())
        .order_by(DocumentWorkflow::id.desc())
}

/// Loads what [`list_item`] reads.
pub(crate) fn with_list_details(workflows: db::Builder<DocumentWorkflow>) -> db::Builder<DocumentWorkflow> {
    workflows.with((
        DocumentWorkflow::original_document,
        DocumentWorkflow::created_by_user,
        DocumentWorkflow::levels
            .query(|levels| {
                levels
                    .filter(DocumentWorkflowLevel::deleted_at.is_null())
                    .order_by(DocumentWorkflowLevel::level.asc())
            })
            .with(
                DocumentWorkflowLevel::participants
                    .query(|participants| participants.filter(DocumentWorkflowParticipant::deleted_at.is_null()))
                    .with(
                        DocumentWorkflowParticipant::fields
                            .query(|fields| fields.filter(DocumentWorkflowField::deleted_at.is_null())),
                    ),
            ),
    ))
}

pub(crate) async fn list_item(viewer: &User, workflow: &DocumentWorkflow) -> laravel::Result<WorkflowListItem> {
    Ok(list_items(viewer, std::slice::from_ref(workflow)).await?.remove(0))
}

/// The list rows of `workflows`, in order, with the deadlines of them all looked up at once.
pub(crate) async fn list_items(
    viewer: &User,
    workflows: &[DocumentWorkflow],
) -> laravel::Result<Vec<WorkflowListItem>> {
    let Some(first) = workflows.first() else {
        return Ok(Vec::new());
    };
    let waiting: Vec<uuid::Uuid> = workflows
        .iter()
        .filter(|workflow| workflow.status == WorkflowStatus::Pending)
        .flat_map(|workflow| {
            workflow.levels.iter().flat_map(|level| {
                level
                    .participants
                    .iter()
                    .filter(|participant| participant.is_waiting_in(level))
            })
        })
        .map(|participant| participant.id)
        .collect();
    let deadlines = DocumentWorkflowReminder::deadlines_of(first.tenant_id, &waiting).await?;

    let mut items = Vec::with_capacity(workflows.len());
    for workflow in workflows {
        items.push(row(viewer, workflow, &deadlines).await?);
    }

    Ok(items)
}

async fn row(
    viewer: &User,
    workflow: &DocumentWorkflow,
    deadlines: &HashMap<uuid::Uuid, Timestamp>,
) -> laravel::Result<WorkflowListItem> {
    let participants = workflow.levels.iter().flat_map(|level| level.participants.iter());
    let deadline_at = participants
        .clone()
        .filter_map(|participant| deadlines.get(&participant.id))
        .min();

    let current_level_name = workflow.current_level.and_then(|current| {
        workflow
            .levels
            .iter()
            .find(|level| level.level == current)
            .map(DocumentWorkflowLevel::display_name)
    });

    Ok(WorkflowListItem {
        id: workflow.id,
        name: workflow.name.clone(),
        r#type: workflow.r#type,
        status: workflow.status,
        document: WorkflowListDocument {
            id: workflow.original_document.id,
            original_filename: workflow.original_document.original_filename.clone(),
        },
        created_by: WorkflowListUser {
            id: workflow.created_by_user.id,
            name: workflow.created_by_user.name.clone(),
        },
        current_level: workflow.current_level,
        current_level_name,
        level_count: workflow.levels.len() as u64,
        signatory_count: participants.clone().count() as u64,
        approved_count: participants
            .filter(|participant| participant.status == ParticipantStatus::Approved)
            .count() as u64,
        created_at: workflow.created_at.to_string(),
        started_at: workflow.started_at.as_ref().map(ToString::to_string),
        completed_at: workflow.completed_at.as_ref().map(ToString::to_string),
        deadline_at: deadline_at.as_ref().map(ToString::to_string),
        signed: workflow.signed_document_id.is_some(),
        can: WorkflowAbilities {
            update: workflow.allows(WorkflowAction::Edit)
                && viewer.can(DocumentWorkflowPolicy::update, workflow).await?,
            discard: workflow.allows(WorkflowAction::Discard)
                && viewer.can(DocumentWorkflowPolicy::discard, workflow).await?,
            download: viewer
                .can(DocumentPolicy::download, &*workflow.original_document)
                .await?,
            place_new_boxes: may_place_new_boxes(
                viewer,
                workflow,
                workflow.levels.iter().flat_map(|level| level.participants.iter()),
            )
            .await?,
        },
    })
}

/// The workflows the user signs or approves in, at any level.
pub(crate) async fn participating_workflow_ids(
    tenant_id: uuid::Uuid,
    user_id: uuid::Uuid,
) -> laravel::Result<Vec<uuid::Uuid>> {
    DocumentWorkflow::signed_in_by(tenant_id, user_id)
        .pluck(DocumentWorkflowLevel::document_workflow_id)
        .await
}

/// How many workflows are in each status: every one in the tenant, or with `involving`, only
/// those the user started or takes part in.
pub(crate) async fn status_counts(
    tenant_id: uuid::Uuid,
    involving: Option<(uuid::Uuid, &[uuid::Uuid])>,
) -> laravel::Result<WorkflowStatusCounts> {
    let rows: Vec<(WorkflowStatus, u64)> = db::table("document_workflows")
        .select(("status", col("*").count()))
        .filter(col("tenant_id").eq(tenant_id) & col("deleted_at").is_null())
        .filter(
            involving
                .map(|(user_id, participating)| col("created_by_user_id").eq(user_id) | col("id").is_in(participating)),
        )
        .group_by(["status"])
        .get()
        .await?;

    let mut counts = WorkflowStatusCounts::default();

    for (status, count) in rows {
        match status {
            WorkflowStatus::Draft => counts.draft = count,
            WorkflowStatus::Pending => counts.pending = count,
            WorkflowStatus::RecallPending => counts.recall_pending = count,
            WorkflowStatus::Approved => counts.approved = count,
            WorkflowStatus::Rejected => counts.rejected = count,
            WorkflowStatus::Recalled => counts.recalled = count,
            WorkflowStatus::Cancelled => counts.cancelled = count,
        }
    }

    Ok(counts)
}
