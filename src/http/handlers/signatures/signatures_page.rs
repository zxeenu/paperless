use laravel::Enum;
use laravel::auth::Authenticated;
use laravel::db::{self, sqlx::types::uuid};
use laravel::http::Query;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use laravel::model::Relation as _;
use route_macros::get;
use serde::{Deserialize, Serialize};

use super::saved::{SavedSignature, saved_signature};
use crate::models::{
    DocumentWorkflow, DocumentWorkflowField, DocumentWorkflowLevel, DocumentWorkflowParticipant, ParticipantStatus,
    User, WorkflowLevelStatus, WorkflowStatus, WorkflowType,
};
use crate::tenancy::current_tenant_id;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignatureTab {
    /// The user's level is active and they haven't decided yet.
    #[default]
    Waiting,
    /// The user is in a later level of a running workflow.
    Upcoming,
    /// The user has approved or rejected.
    Completed,
}

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct SignaturesQuery {
    #[default]
    pub tab: SignatureTab,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignaturesPageProps {
    pub title: String,
    pub tab: SignatureTab,
    pub requests: Vec<SignatureRequest>,
    pub counts: SignatureTabCounts,
    pub saved_signature: Option<SavedSignature>,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignatureTabCounts {
    pub waiting: u64,
    pub upcoming: u64,
    pub completed: u64,
}

/// One workflow the user signs in, from their point of view.
#[derive(Serialize, schemars::JsonSchema)]
pub struct SignatureRequest {
    pub participant_id: uuid::Uuid,
    pub status: ParticipantStatus,
    pub decided_at: Option<String>,
    pub rejection_reason: Option<String>,

    pub workflow: SignatureRequestWorkflow,
    pub document: SignatureRequestDocument,
    pub requested_by: SignatureRequestUser,

    /// The user's level, and when it became active.
    pub level: i16,
    pub level_name: String,
    pub requested_at: Option<String>,

    pub box_count: u64,
    pub pages: Vec<i32>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignatureRequestWorkflow {
    pub id: uuid::Uuid,
    pub name: String,
    pub r#type: WorkflowType,
    pub status: WorkflowStatus,
    pub current_level: Option<i16>,
    pub level_count: i16,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignatureRequestDocument {
    pub id: uuid::Uuid,
    pub original_filename: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignatureRequestUser {
    pub id: uuid::Uuid,
    pub name: String,
}

/// The workflows the signed-in user signs in, split by where they stand.
#[get(path = "/signatures", group = Web, props = SignaturesPageProps, query = SignaturesQuery)]
pub async fn handler(user: Authenticated<User>, Query(query): Query<SignaturesQuery>) -> laravel::Result<Page> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;

    let paginator = with_request_details(participations(query.tab, tenant_id, user.id).await?)
        .order_by(DocumentWorkflowParticipant::updated_at.desc())
        .order_by(DocumentWorkflowParticipant::id.desc())
        .paginate(25)
        .await?;

    let current_page = paginator.current_page();
    let last_page = paginator.last_page();
    let per_page = paginator.per_page();
    let total = paginator.total();

    let requests = paginator.into_items().iter().map(signature_request).collect();

    let counts = SignatureTabCounts {
        waiting: participations(SignatureTab::Waiting, tenant_id, user.id)
            .await?
            .count()
            .await?,
        upcoming: participations(SignatureTab::Upcoming, tenant_id, user.id)
            .await?
            .count()
            .await?,
        completed: participations(SignatureTab::Completed, tenant_id, user.id)
            .await?
            .count()
            .await?,
    };

    let saved_signature = saved_signature(tenant_id, user.id).await?;

    Ok(inertia::render(
        "Signatures/Index",
        SignaturesPageProps {
            title: "Signatures".to_string(),
            tab: query.tab,
            requests,
            counts,
            saved_signature,
            current_page,
            last_page,
            per_page,
            total,
        },
    ))
}

/// Loads what [`signature_request`] reads.
pub(crate) fn with_request_details(
    participations: db::Builder<DocumentWorkflowParticipant>,
) -> db::Builder<DocumentWorkflowParticipant> {
    participations.with((
        DocumentWorkflowParticipant::document_workflow_level.with(
            DocumentWorkflowLevel::document_workflow
                .with((DocumentWorkflow::original_document, DocumentWorkflow::created_by_user)),
        ),
        DocumentWorkflowParticipant::fields.query(|fields| fields.filter(DocumentWorkflowField::deleted_at.is_null())),
    ))
}

/// The user's participations that belong in the tab.
pub(crate) async fn participations(
    tab: SignatureTab,
    tenant_id: uuid::Uuid,
    user_id: uuid::Uuid,
) -> laravel::Result<db::Builder<DocumentWorkflowParticipant>> {
    let mine = DocumentWorkflowParticipant::query().filter(
        DocumentWorkflowParticipant::tenant_id.eq(tenant_id)
            & DocumentWorkflowParticipant::user_id.eq(user_id)
            & DocumentWorkflowParticipant::deleted_at.is_null(),
    );

    // A recall pauses a workflow, so nobody is waited on, but later levels may still come.
    let (workflow_statuses, level_status) = match tab {
        SignatureTab::Completed => {
            return Ok(mine.filter(
                DocumentWorkflowParticipant::status.is_in([ParticipantStatus::Approved, ParticipantStatus::Rejected]),
            ));
        }
        SignatureTab::Waiting => (vec![WorkflowStatus::Pending], WorkflowLevelStatus::Active),
        SignatureTab::Upcoming => (
            vec![WorkflowStatus::Pending, WorkflowStatus::RecallPending],
            WorkflowLevelStatus::Pending,
        ),
    };

    let workflow_ids = DocumentWorkflow::query()
        .filter(
            DocumentWorkflow::tenant_id.eq(tenant_id)
                & DocumentWorkflow::status.is_in(workflow_statuses)
                & DocumentWorkflow::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflow::id)
        .await?;

    let level_ids = DocumentWorkflowLevel::query()
        .filter(
            DocumentWorkflowLevel::document_workflow_id.is_in(&workflow_ids)
                & DocumentWorkflowLevel::status.eq(level_status)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowLevel::id)
        .await?;

    Ok(mine.filter(
        DocumentWorkflowParticipant::status.eq(ParticipantStatus::Pending)
            & DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids),
    ))
}

pub(crate) fn signature_request(participant: &DocumentWorkflowParticipant) -> SignatureRequest {
    let level = &participant.document_workflow_level;
    let workflow = &level.document_workflow;

    let mut pages: Vec<i32> = participant.fields.iter().map(|field| field.page).collect();
    pages.sort_unstable();
    pages.dedup();

    SignatureRequest {
        participant_id: participant.id,
        status: participant.status,
        decided_at: participant.decision_at.as_ref().map(ToString::to_string),
        rejection_reason: participant.rejection_reason.clone(),
        workflow: SignatureRequestWorkflow {
            id: workflow.id,
            name: workflow.name.clone(),
            r#type: workflow.r#type,
            status: workflow.status,
            current_level: workflow.current_level,
            level_count: workflow.max_level,
        },
        document: SignatureRequestDocument {
            id: workflow.original_document.id,
            original_filename: workflow.original_document.original_filename.clone(),
        },
        requested_by: SignatureRequestUser {
            id: workflow.created_by_user.id,
            name: workflow.created_by_user.name.clone(),
        },
        level: level.level,
        level_name: level.name.clone().unwrap_or_else(|| format!("Level {}", level.level)),
        requested_at: level.activated_at.as_ref().map(ToString::to_string),
        box_count: participant.fields.len() as u64,
        pages,
    }
}
