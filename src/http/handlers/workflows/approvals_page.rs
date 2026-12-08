use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use laravel::model::Relation as _;
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{
    AuditActorType, Document, DocumentPolicy, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField,
    DocumentWorkflowLevel, DocumentWorkflowParticipant, DocumentWorkflowPolicy, ParticipantStatus, User,
    WorkflowAction, WorkflowLevelStatus, WorkflowStatus, WorkflowType,
};

#[derive(Serialize, schemars::JsonSchema)]
pub struct WorkflowApprovalsPageProps {
    pub title: String,
    pub workflow: ApprovalsWorkflow,
    pub levels: Vec<ApprovalLevel>,
    /// What happened to the workflow, newest first.
    pub history: Vec<ApprovalHistoryEntry>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ApprovalsWorkflow {
    pub id: uuid::Uuid,
    pub name: String,
    pub r#type: WorkflowType,
    pub status: WorkflowStatus,
    pub current_level: Option<i16>,
    pub document: ApprovalsDocument,
    pub created_by: ApprovalsUser,
    pub created_at: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    /// The copy with every signature stamped in, once it's been made after approval.
    pub signed_document: Option<SignedDocument>,
    pub can: ApprovalsAbilities,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignedDocument {
    pub id: uuid::Uuid,
    pub original_filename: String,
    /// The SHA-256 of the signed PDF, to check a copy against.
    pub sha256: Option<String>,
    pub size_bytes: Option<i64>,
    pub created_at: String,
}

/// What the viewer may do with the workflow, from the policies its actions are authorized by.
#[derive(Serialize, schemars::JsonSchema)]
pub struct ApprovalsAbilities {
    /// Change it and place its signature boxes: `DocumentWorkflowPolicy::update`, while its status
    /// allows editing (a draft).
    pub update: bool,
    /// Download the document and its signed copy: `DocumentPolicy::download`.
    pub download: bool,
    /// Make the signed copy: `DocumentWorkflowPolicy::retry_signing`, while its status allows a
    /// signed copy (approved) and none was made yet.
    pub retry_signing: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ApprovalsDocument {
    pub id: uuid::Uuid,
    pub original_filename: String,
    pub size_bytes: Option<i64>,
    /// The SHA-256 recorded when the workflow started, which the signed copy was checked against.
    pub sha256: Option<String>,
    pub uploaded_at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ApprovalsUser {
    pub id: uuid::Uuid,
    pub name: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ApprovalLevel {
    pub id: uuid::Uuid,
    pub level: i16,
    pub name: String,
    pub status: WorkflowLevelStatus,
    pub activated_at: Option<String>,
    pub completed_at: Option<String>,
    pub approvers: Vec<Approver>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct Approver {
    pub participant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub name: String,
    pub email: String,
    pub status: ParticipantStatus,
    pub decided_at: Option<String>,
    pub rejection_reason: Option<String>,
    pub box_count: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ApprovalHistoryEntry {
    pub id: uuid::Uuid,
    /// Such as `workflow.started`.
    pub action: String,
    /// Who did it; `None` when the system did.
    pub actor_name: Option<String>,
    /// Who really did it, when they were impersonating `actor_name`.
    pub impersonator_name: Option<String>,
    pub created_at: String,
}

/// Where a workflow's approvals stand: each level, who approves in it, and what they decided.
#[get(
    path = "/workflows/{document_workflow}/approvals",
    group = Web,
    props = WorkflowApprovalsPageProps,
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new())
)]
pub async fn handler(user: Authenticated<User>, Bound(mut workflow): Bound<DocumentWorkflow>) -> laravel::Result<Page> {
    workflow.ensure_exists()?;
    user.authorize(DocumentWorkflowPolicy::view, &workflow).await?;

    workflow
        .load((
            DocumentWorkflow::original_document,
            DocumentWorkflow::created_by_user,
            DocumentWorkflow::audit_logs
                .query(|logs| {
                    logs.order_by(DocumentWorkflowAuditLog::created_at.desc())
                        .order_by(DocumentWorkflowAuditLog::id.desc())
                })
                .with((DocumentWorkflowAuditLog::user, DocumentWorkflowAuditLog::impersonator)),
        ))
        .await?;

    let levels = approval_levels(workflow.id).await?;

    let history = workflow
        .audit_logs
        .iter()
        .map(|entry| ApprovalHistoryEntry {
            id: entry.id,
            action: entry.action.clone(),
            actor_name: match entry.actor_type {
                AuditActorType::User => entry.user.as_ref().map(|user| user.name.clone()),
                AuditActorType::System => None,
            },
            impersonator_name: entry.impersonator.as_ref().map(|user| user.name.clone()),
            created_at: entry.created_at.to_string(),
        })
        .collect();

    let signed_document = match workflow.signed_document_id {
        Some(id) => Document::find(id).await?.map(|document| SignedDocument {
            id: document.id,
            original_filename: document.original_filename,
            sha256: document.sha256,
            size_bytes: document.size_bytes,
            created_at: document.created_at.to_string(),
        }),
        None => None,
    };
    let can = ApprovalsAbilities {
        update: workflow.allows(WorkflowAction::Edit) && user.can(DocumentWorkflowPolicy::update, &workflow).await?,
        download: user.can(DocumentPolicy::download, &*workflow.original_document).await?,
        retry_signing: workflow.allows(WorkflowAction::MakeSignedCopy)
            && workflow.signed_document_id.is_none()
            && user.can(DocumentWorkflowPolicy::retry_signing, &workflow).await?,
    };

    Ok(inertia::render(
        "Workflows/Approvals",
        WorkflowApprovalsPageProps {
            title: format!("Approvals · {}", workflow.name),
            workflow: ApprovalsWorkflow {
                id: workflow.id,
                name: workflow.name.clone(),
                r#type: workflow.r#type,
                status: workflow.status,
                current_level: workflow.current_level,
                document: ApprovalsDocument {
                    id: workflow.original_document.id,
                    original_filename: workflow.original_document.original_filename.clone(),
                    size_bytes: workflow.original_document.size_bytes,
                    sha256: workflow
                        .original_document_sha256
                        .clone()
                        .or_else(|| workflow.original_document.sha256.clone()),
                    uploaded_at: workflow
                        .original_document
                        .upload_ended
                        .as_ref()
                        .unwrap_or(&workflow.original_document.upload_started)
                        .to_string(),
                },
                created_by: ApprovalsUser {
                    id: workflow.created_by_user.id,
                    name: workflow.created_by_user.name.clone(),
                },
                created_at: workflow.created_at.to_string(),
                started_at: workflow.started_at.as_ref().map(ToString::to_string),
                completed_at: workflow.completed_at.as_ref().map(ToString::to_string),
                signed_document,
                can,
            },
            levels,
            history,
        },
    ))
}

/// The workflow's levels in order, with who approves in each and what they decided.
pub async fn approval_levels(workflow_id: uuid::Uuid) -> laravel::Result<Vec<ApprovalLevel>> {
    let levels = DocumentWorkflowLevel::query()
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow_id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflowLevel::level.asc())
        .with(
            DocumentWorkflowLevel::participants
                .query(|participants| {
                    participants
                        .filter(DocumentWorkflowParticipant::deleted_at.is_null())
                        .order_by(DocumentWorkflowParticipant::created_at.asc())
                })
                .with((
                    DocumentWorkflowParticipant::user,
                    DocumentWorkflowParticipant::fields
                        .query(|fields| fields.filter(DocumentWorkflowField::deleted_at.is_null())),
                )),
        )
        .get()
        .await?;

    Ok(levels.iter().map(approval_level).collect())
}

fn approval_level(level: &DocumentWorkflowLevel) -> ApprovalLevel {
    ApprovalLevel {
        id: level.id,
        level: level.level,
        name: level.name.clone().unwrap_or_else(|| format!("Level {}", level.level)),
        status: level.status,
        activated_at: level.activated_at.as_ref().map(ToString::to_string),
        completed_at: level.completed_at.as_ref().map(ToString::to_string),
        approvers: level
            .participants
            .iter()
            .map(|participant| Approver {
                participant_id: participant.id,
                user_id: participant.user_id,
                name: participant.user.name.clone(),
                email: participant.user.email.clone(),
                status: participant.status,
                decided_at: participant.decision_at.as_ref().map(ToString::to_string),
                rejection_reason: participant.rejection_reason.clone(),
                box_count: participant.fields.len() as u64,
            })
            .collect(),
    }
}
