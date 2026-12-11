use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use laravel::routing::Bound;
use laravel::session::Session;
use laravel::storage;
use laravel::time::ToSpan;
use route_macros::get;
use serde::Serialize;

use super::approval::electronic_signature::{self, ElectronicSignatureReview};
use super::approvals_page::{ApprovalLevel, approval_levels};
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{
    ConfigKey, Document, DocumentWorkflow, DocumentWorkflowLevel, DocumentWorkflowParticipant, DynamicTenantConfig,
    IdentityConfirmation, ParticipantStatus, User, WorkflowAction, WorkflowLevelStatus, WorkflowStatus, WorkflowType,
};
use crate::two_factor;

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowReviewPageProps {
    pub title: String,
    pub workflow: ReviewWorkflow,
    pub document: ReviewDocument,
    pub participation: ReviewParticipation,
    /// Set for electronic-signature workflows.
    pub electronic_signature: Option<ElectronicSignatureReview>,
    /// Every level, with who has approved and who is still to approve.
    pub levels: Vec<ApprovalLevel>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ReviewWorkflow {
    pub id: uuid::Uuid,
    pub name: String,
    pub r#type: WorkflowType,
    pub status: WorkflowStatus,
    pub requested_by: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ReviewDocument {
    pub id: uuid::Uuid,
    pub original_filename: String,
    /// A short-lived link to the PDF, for showing it.
    pub url: String,
}

/// Where the signed-in user stands in the workflow.
#[derive(Serialize, schemars::JsonSchema)]
pub struct ReviewParticipation {
    pub participant_id: uuid::Uuid,
    pub level: i16,
    pub level_name: String,
    pub status: ParticipantStatus,
    pub decided_at: Option<String>,
    pub rejection_reason: Option<String>,
    /// How they confirmed it was them when they decided, if they did.
    pub identity_confirmed_with: Option<IdentityConfirmation>,
    /// Whether their level is active and they haven't decided yet.
    pub can_decide: bool,
    /// Whether deciding asks them to confirm it's them: the organization asks, and they haven't
    /// in the last few minutes. The decision answers 428 if that runs out while the page is open.
    pub must_confirm_identity: bool,
    /// What confirming asks for: a code if they use an authenticator app, or else their password.
    pub confirms_identity_with: IdentityConfirmation,
}

/// The document a signatory reviews, with whatever its workflow type asks of them.
#[get(
    path = "/workflows/{document_workflow}/review",
    group = Web,
    props = WorkflowReviewPageProps,
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    session: Session,
    Bound(workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<Page> {
    workflow.ensure_exists()?;

    let levels = DocumentWorkflowLevel::query()
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflowLevel::level.asc())
        .get()
        .await?;

    let level_ids: Vec<uuid::Uuid> = levels.iter().map(|level| level.id).collect();

    let participations = DocumentWorkflowParticipant::query()
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                & DocumentWorkflowParticipant::user_id.eq(user.id)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .get()
        .await?;

    // Someone in several levels reviews as the one that's active, if any.
    let (participant, level) = levels
        .iter()
        .filter_map(|level| {
            participations
                .iter()
                .find(|participant| participant.document_workflow_level_id == level.id)
                .map(|participant| (participant, level))
        })
        .max_by_key(|(_, level)| level.status == WorkflowLevelStatus::Active)
        .ok_or_else(|| laravel::abort_with(StatusCode::FORBIDDEN, "You aren't a signatory in this workflow."))?;

    let document = Document::find_or_fail(workflow.original_document_id).await?;
    let requested_by = User::find_or_fail(workflow.created_by_user_id).await?;

    let can_decide = workflow.allows(WorkflowAction::Decide)
        && level.status == WorkflowLevelStatus::Active
        && participant.status == ParticipantStatus::Pending;

    let must_confirm_identity = can_decide
        && DynamicTenantConfig::flag(workflow.tenant_id, ConfigKey::ConfirmIdentityWhenSigning).await?
        && two_factor::recently_confirmed(&session, &user).is_none();

    let electronic_signature = match workflow.r#type {
        WorkflowType::ElectronicSignature => Some(electronic_signature::review(participant).await?),
    };

    Ok(inertia::render(
        "Workflows/Review",
        WorkflowReviewPageProps {
            title: format!("Review · {}", workflow.name),
            workflow: ReviewWorkflow {
                id: workflow.id,
                name: workflow.name.clone(),
                r#type: workflow.r#type,
                status: workflow.status,
                requested_by: requested_by.name,
            },
            document: ReviewDocument {
                id: document.id,
                url: storage::temporary_url(&document.storage_key, 30.minutes()).await?,
                original_filename: document.original_filename,
            },
            participation: ReviewParticipation {
                participant_id: participant.id,
                level: level.level,
                level_name: level.name.clone().unwrap_or_else(|| format!("Level {}", level.level)),
                status: participant.status,
                decided_at: participant.decision_at.as_ref().map(ToString::to_string),
                rejection_reason: participant.rejection_reason.clone(),
                identity_confirmed_with: participant.identity_confirmed_with,
                can_decide,
                must_confirm_identity,
                confirms_identity_with: two_factor::confirms_with(&user),
            },
            electronic_signature,
            levels: approval_levels(workflow.id).await?,
        },
    ))
}
