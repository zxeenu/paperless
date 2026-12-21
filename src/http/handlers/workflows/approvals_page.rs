use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use laravel::model::Relation as _;
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use super::fields_update_action::may_place_new_boxes;
use crate::http::middleware::EnsureTenantOwnership;
use crate::signing::activity_title;
use crate::signing::wording::Wording;
use laravel::time::Timestamp;

use crate::models::{
    CantSign, Document, DocumentPolicy, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField,
    DocumentWorkflowLevel, DocumentWorkflowParticipant, DocumentWorkflowPolicy, DocumentWorkflowRecall,
    DocumentWorkflowReminder, DocumentWorkflowSigningAttempt, IdentityConfirmation, Language, ParticipantStatus,
    RecallStatus, User, WorkflowAction, WorkflowLevelStatus, WorkflowStatus, WorkflowType,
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
    /// When making the signed copy last failed for good; `None` while it's still being made, or
    /// once it's made.
    pub signing_failed_at: Option<String>,
    /// Seconds, by the server's clock, until retrying the signed copy makes sense: for a minute
    /// after approval it's probably still being made. `None` once it may be retried, or when
    /// there's nothing to retry.
    pub retry_signing_in: Option<u64>,
    /// The recall request waiting for a decision, or the recall that ended the workflow.
    pub recall: Option<ApprovalsRecall>,
    /// Once an administrator cancelled it.
    pub cancellation: Option<ApprovalsCancellation>,
    /// The languages its signed copy's audit trail is written in, one trail each, as saved when
    /// it was created.
    pub audit_trail_languages: Vec<ApprovalsLanguage>,
    pub can: ApprovalsAbilities,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ApprovalsLanguage {
    pub code: String,
    /// In English, such as `Dhivehi`.
    pub name: String,
    /// In the language itself, such as `ދިވެހި`.
    pub native_name: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ApprovalsRecall {
    pub id: uuid::Uuid,
    pub status: RecallStatus,
    pub requested_by: ApprovalsUser,
    pub reason: Option<String>,
    pub requested_at: String,
    /// Who approved it; `None` for a pending request, or a recall that needed no approval.
    pub reviewed_by: Option<ApprovalsUser>,
    pub review_comment: Option<String>,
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
    /// Recall it, or ask to: `DocumentWorkflowPolicy::recall`, while it's running.
    pub recall: bool,
    /// Approve or refuse the pending recall request: `DocumentWorkflowPolicy::decide_recall`,
    /// unless the viewer asked for it.
    pub decide_recall: bool,
    /// Withdraw the pending recall request: whoever asked for it.
    pub withdraw_recall: bool,
    /// Cancel it: `DocumentWorkflowPolicy::cancel`, while it's running or waiting on a recall.
    pub cancel: bool,
    /// Remove signatories who haven't decided, add new ones and place their boxes:
    /// `DocumentWorkflowPolicy::change_signatories`, while it's running and no recall is waiting.
    pub change_signatories: bool,
    /// Place the boxes of signatories added since it started, while one of them is still to
    /// decide: its creator, or whoever may change its signatories (`may_place_new_boxes`).
    pub place_new_boxes: bool,
}

/// Who cancelled the workflow, when and why.
#[derive(Serialize, schemars::JsonSchema)]
pub struct ApprovalsCancellation {
    pub cancelled_by: ApprovalsUser,
    pub reason: Option<String>,
    pub cancelled_at: String,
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
    /// Days its signatories have to decide once it's active; `None` for no limit.
    pub sla_days: Option<i16>,
    /// Whether signatories can still join it or be removed from it: it hasn't finished.
    pub open: bool,
    pub approvers: Vec<Approver>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct Approver {
    pub participant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub name: String,
    pub email: String,
    pub status: ParticipantStatus,
    /// Still to decide, in a level that hasn't finished.
    pub waiting: bool,
    pub decided_at: Option<String>,
    pub rejection_reason: Option<String>,
    /// How they confirmed it was them when they decided, if they did.
    pub identity_confirmed_with: Option<IdentityConfirmation>,
    pub box_count: u64,
    /// Why they can't sign any more, while they're still to decide.
    pub cant_sign: Option<CantSign>,
    /// When their time to sign runs out, while they're still to decide in a level that has one.
    pub deadline_at: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ApprovalHistoryEntry {
    pub id: uuid::Uuid,
    /// Such as `workflow.started`.
    pub action: String,
    /// Who did it; `None` when the system did.
    pub actor_name: Option<String>,
    /// What happened, naming who did it, in the page's language.
    pub title: String,
    /// Who really did it, when they were impersonating `actor_name`.
    pub impersonator_name: Option<String>,
    /// What it involved, one line each, as the signed copy's audit trail says it, in the page's
    /// language.
    pub details: Vec<String>,
    /// The IP address the person acted from; `None` for Paperless's own entries.
    pub ip_address: Option<String>,
    /// The browser they used.
    pub user_agent: Option<String>,
    pub created_at: String,
}

/// How long a signed copy usually takes after approval, before retrying it makes sense.
const USUAL_SIGNING_SECONDS: i64 = 60;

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
            DocumentWorkflow::levels
                .query(|levels| levels.filter(DocumentWorkflowLevel::deleted_at.is_null()))
                .with(
                    DocumentWorkflowLevel::participants
                        .query(|participants| participants.filter(DocumentWorkflowParticipant::deleted_at.is_null()))
                        .with(
                            DocumentWorkflowParticipant::fields
                                .query(|fields| fields.filter(DocumentWorkflowField::deleted_at.is_null())),
                        ),
                ),
            DocumentWorkflow::audit_logs
                .query(|logs| {
                    logs.order_by(DocumentWorkflowAuditLog::created_at.desc())
                        .order_by(DocumentWorkflowAuditLog::id.desc())
                })
                .with((DocumentWorkflowAuditLog::user, DocumentWorkflowAuditLog::impersonator)),
        ))
        .await?;

    let levels = approval_levels(workflow.tenant_id, workflow.id).await?;
    let audit_trail_languages = audit_trail_languages(&workflow.audit_trail_languages).await?;

    let wording = Wording::current();
    let history = workflow
        .audit_logs
        .iter()
        .map(|entry| ApprovalHistoryEntry {
            id: entry.id,
            action: entry.action.clone(),
            actor_name: entry.actor().map(|(name, _)| name),
            title: activity_title(entry, &wording),
            impersonator_name: entry.impersonated_by().map(|(name, _)| name),
            details: entry.details_in(&|english| wording.say(english).to_string(), &|english, values| {
                wording.fill(english, values)
            }),
            ip_address: entry.ip_address.clone(),
            user_agent: entry.user_agent.clone(),
            created_at: entry.created_at.to_string(),
        })
        .collect();

    let signed_document = match workflow.signed_document_id {
        Some(id) => Document::scoped(workflow.tenant_id)
            .find(id)
            .await?
            .map(|document| SignedDocument {
                id: document.id,
                original_filename: document.original_filename,
                sha256: document.sha256,
                size_bytes: document.size_bytes,
                created_at: document.created_at.to_string(),
            }),
        None => None,
    };
    let recall = current_recall(&workflow).await?;
    let cancellation = match (workflow.cancelled_by_user_id, &workflow.cancelled_at) {
        (Some(id), Some(at)) => User::find(id).await?.map(|by| ApprovalsCancellation {
            cancelled_by: ApprovalsUser {
                id: by.id,
                name: by.name,
            },
            reason: workflow.cancellation_reason.clone(),
            cancelled_at: at.to_string(),
        }),
        _ => None,
    };
    let signing_failed_at = DocumentWorkflowSigningAttempt::gave_up_at(&workflow).await?;
    let retry_signing_in = match (&workflow.completed_at, &signed_document, &signing_failed_at) {
        (Some(approved_at), None, None) if workflow.status == WorkflowStatus::Approved => {
            let waited = laravel::now().timestamp().as_second() - approved_at.as_second();
            u64::try_from(USUAL_SIGNING_SECONDS - waited)
                .ok()
                .filter(|left| *left > 0)
        }
        _ => None,
    };
    let pending_request = recall.as_ref().filter(|recall| recall.status == RecallStatus::Pending);

    let can = ApprovalsAbilities {
        recall: workflow.allows(WorkflowAction::Recall) && user.can(DocumentWorkflowPolicy::recall, &workflow).await?,
        decide_recall: match pending_request {
            Some(request) => {
                request.requested_by.id != user.id && user.can(DocumentWorkflowPolicy::decide_recall, &workflow).await?
            }
            None => false,
        },
        withdraw_recall: pending_request.is_some_and(|request| request.requested_by.id == user.id),
        cancel: workflow.allows(WorkflowAction::Cancel) && user.can(DocumentWorkflowPolicy::cancel, &workflow).await?,
        place_new_boxes: may_place_new_boxes(
            &user,
            &workflow,
            workflow.levels.iter().flat_map(|level| level.participants.iter()),
        )
        .await?,
        change_signatories: workflow.allows(WorkflowAction::ChangeSignatories)
            && user.can(DocumentWorkflowPolicy::change_signatories, &workflow).await?,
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
                signing_failed_at: signing_failed_at.map(|at| at.to_string()),
                retry_signing_in,
                audit_trail_languages,
                recall,
                cancellation,
                can,
            },
            levels,
            history,
        },
    ))
}

async fn current_recall(workflow: &DocumentWorkflow) -> laravel::Result<Option<ApprovalsRecall>> {
    let status = match workflow.status {
        WorkflowStatus::RecallPending => RecallStatus::Pending,
        WorkflowStatus::Recalled => RecallStatus::Approved,
        _ => return Ok(None),
    };

    let Some(recall) = DocumentWorkflowRecall::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowRecall::document_workflow_id.eq(workflow.id) & DocumentWorkflowRecall::status.eq(status),
        )
        .order_by(DocumentWorkflowRecall::created_at.desc())
        .with((
            DocumentWorkflowRecall::requested_by_user,
            DocumentWorkflowRecall::reviewed_by_user,
        ))
        .first()
        .await?
    else {
        return Ok(None);
    };

    Ok(Some(ApprovalsRecall {
        id: recall.id,
        status: recall.status,
        requested_by: ApprovalsUser {
            id: recall.requested_by_user.id,
            name: recall.requested_by_user.name.clone(),
        },
        reason: recall.reason.clone(),
        requested_at: recall.created_at.to_string(),
        reviewed_by: recall.reviewed_by_user.as_ref().map(|user| ApprovalsUser {
            id: user.id,
            name: user.name.clone(),
        }),
        review_comment: recall.review_comment.clone(),
    }))
}

/// The workflow's levels in order, with who approves in each and what they decided.
pub async fn approval_levels(tenant_id: uuid::Uuid, workflow_id: uuid::Uuid) -> laravel::Result<Vec<ApprovalLevel>> {
    let levels = DocumentWorkflowLevel::scoped(tenant_id)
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

    let undecided: Vec<&User> = levels
        .iter()
        .flat_map(|level| level.participants.iter())
        .filter(|participant| participant.status == ParticipantStatus::Pending)
        .map(|participant| &*participant.user)
        .collect();
    let cant_sign = match levels.first() {
        Some(level) => DocumentWorkflowParticipant::cant_sign(level.tenant_id, &undecided).await?,
        None => HashMap::new(),
    };
    let waiting: Vec<uuid::Uuid> = levels
        .iter()
        .flat_map(|level| {
            level
                .participants
                .iter()
                .filter(|participant| participant.is_waiting_in(level))
        })
        .map(|participant| participant.id)
        .collect();
    let deadlines = DocumentWorkflowReminder::deadlines_of(tenant_id, &waiting).await?;

    Ok(levels
        .iter()
        .map(|level| approval_level(level, &cant_sign, &deadlines))
        .collect())
}

fn approval_level(
    level: &DocumentWorkflowLevel,
    cant_sign: &HashMap<uuid::Uuid, CantSign>,
    deadlines: &HashMap<uuid::Uuid, Timestamp>,
) -> ApprovalLevel {
    ApprovalLevel {
        id: level.id,
        level: level.level,
        name: level.display_name(),
        status: level.status,
        activated_at: level.activated_at.as_ref().map(ToString::to_string),
        completed_at: level.completed_at.as_ref().map(ToString::to_string),
        sla_days: level.sla_days,
        open: level.is_open(),
        approvers: level
            .participants
            .iter()
            .map(|participant| {
                let (name, email) = participant.signatory();
                Approver {
                    participant_id: participant.id,
                    user_id: participant.user_id,
                    name,
                    email,
                    status: participant.status,
                    waiting: participant.is_waiting_in(level),
                    decided_at: participant.decision_at.as_ref().map(ToString::to_string),
                    rejection_reason: participant.rejection_reason.clone(),
                    identity_confirmed_with: participant.identity_confirmed_with,
                    box_count: participant.fields.len() as u64,
                    cant_sign: participant
                        .is_waiting_in(level)
                        .then(|| cant_sign.get(&participant.user_id).copied())
                        .flatten(),
                    deadline_at: participant
                        .is_waiting_in(level)
                        .then(|| deadlines.get(&participant.id).map(ToString::to_string))
                        .flatten(),
                }
            })
            .collect(),
    }
}

/// `codes` with their names, in order; English isn't a row, and a language deleted since keeps
/// its code as its name.
async fn audit_trail_languages(codes: &[String]) -> laravel::Result<Vec<ApprovalsLanguage>> {
    let languages: HashMap<String, Language> = Language::query()
        .filter(Language::code.is_in(codes))
        .get()
        .await?
        .into_iter()
        .map(|language| (language.code.clone(), language))
        .collect();

    Ok(codes
        .iter()
        .map(|code| match languages.get(code) {
            Some(language) => ApprovalsLanguage {
                code: code.clone(),
                name: language.name.clone(),
                native_name: language.native_name.clone(),
            },
            None if code == Language::ENGLISH => ApprovalsLanguage {
                code: code.clone(),
                name: "English".to_string(),
                native_name: "English".to_string(),
            },
            None => ApprovalsLanguage {
                code: code.clone(),
                name: code.clone(),
                native_name: code.clone(),
            },
        })
        .collect())
}
