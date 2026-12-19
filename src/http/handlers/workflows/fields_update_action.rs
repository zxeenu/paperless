use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use std::collections::{HashMap, HashSet};

use laravel::db::{self, sqlx::types::uuid};
use laravel::http::Json;
use laravel::model::Relation as _;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::routing::Bound;
use laravel::validation::{InvalidInput, ValidRequest, Validate};
use route_macros::put;
use serde::{Deserialize, Serialize};

use super::review_page;
use super::signature_placement_page::PlacementField;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::User;
use crate::models::{
    DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, DocumentWorkflowPolicy, NotificationType, ParticipantStatus, WorkflowAction,
    WorkflowFieldType, WorkflowLevelStatus,
};
use crate::notifications::{Notification, notify};

/// Rounding to the 7 decimal places the database stores can push a box past the page edge
/// by a hair, so allow that much.
const PAGE_EDGE_TOLERANCE: f64 = 1e-6;

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[validate(authenticated)]
pub struct UpdateFieldsRequest {
    #[validate(max_items(500))]
    pub fields: Vec<FieldInput>,
}

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
pub struct FieldInput {
    pub participant_id: uuid::Uuid,
    #[validate(min_value(1))]
    pub page: i32,
    #[validate(min_value(0), max_value(1))]
    pub x: f64,
    #[validate(min_value(0), max_value(1))]
    pub y: f64,
    #[validate(min_value(0), max_value(1))]
    pub width: f64,
    #[validate(min_value(0), max_value(1))]
    pub height: f64,
    #[validate(min_value(-360), max_value(360))]
    pub rotation: i16,
    /// What fills the box: the signature (the default), the day it's signed, or text the
    /// signatory types.
    #[serde(default = "signature_box")]
    pub r#type: WorkflowFieldType,
    /// Whether a text box must be filled in to approve. Other boxes are always filled.
    #[serde(default = "required_by_default")]
    pub required: bool,
}

fn signature_box() -> WorkflowFieldType {
    WorkflowFieldType::Signature
}

fn required_by_default() -> bool {
    true
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct UpdateFieldsResponse {
    pub fields: Vec<PlacementField>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Message>,
}

/// Replaces the boxes of a draft workflow: signature, date and text boxes.
#[put(
    path = "/workflows/{document_workflow}/fields",
    group = Web,
    body = UpdateFieldsRequest,
    responses(StatusCode::OK),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(workflow): Bound<DocumentWorkflow>,
    request: ValidRequest<UpdateFieldsRequest>,
) -> laravel::Result<Json<UpdateFieldsResponse>> {
    let placing = authorize_placing(&user, &workflow).await?;
    let participants = participants(&workflow).await?;
    let placeable: Vec<uuid::Uuid> = participants
        .iter()
        .filter(|participant| placing.may_place(&workflow, participant))
        .map(|participant| participant.id)
        .collect();

    ensure_fields_are_placeable(&request.fields, &placeable)?;

    replace_fields(&workflow, &user, placing, &placeable, &request.fields).await?;

    let every_box = DocumentWorkflowField::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowField::document_workflow_participant_id.is_in(
                participants
                    .iter()
                    .map(|participant| participant.id)
                    .collect::<Vec<_>>(),
            ),
        )
        .get()
        .await?;

    Ok(Json(UpdateFieldsResponse {
        fields: every_box.iter().map(PlacementField::from).collect(),
        message: Some(Message::info("Signature placement saved.")),
    }))
}

/// Whose boxes may be placed, and by whom: a draft's, all of them, by whoever may edit it; a
/// running workflow's, only those of signatories added after it started who haven't decided and
/// whose boxes haven't been saved yet, by its creator or someone who may change its signatories.
/// Saved boxes are what signatories see, so they stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placing {
    Draft,
    Running,
}

impl Placing {
    fn action(self) -> WorkflowAction {
        match self {
            Placing::Draft => WorkflowAction::PlaceFields,
            Placing::Running => WorkflowAction::ChangeSignatories,
        }
    }

    /// Reads the participant's `fields`, which must be loaded.
    pub fn may_place(self, workflow: &DocumentWorkflow, participant: &DocumentWorkflowParticipant) -> bool {
        match self {
            Placing::Draft => true,
            Placing::Running => {
                participant.status == ParticipantStatus::Pending
                    && participant.deleted_at.is_none()
                    && participant.fields.is_empty()
                    && workflow
                        .started_at
                        .as_ref()
                        .is_some_and(|started| participant.created_at > *started)
            }
        }
    }
}

/// Whether `user` may place boxes on `workflow` while it runs: someone added since it started is
/// still to decide, among `participants`, and the user is its creator or may change signatories.
pub async fn may_place_new_boxes<'a>(
    user: &User,
    workflow: &DocumentWorkflow,
    mut participants: impl Iterator<Item = &'a DocumentWorkflowParticipant>,
) -> laravel::Result<bool> {
    Ok(!workflow.allows(WorkflowAction::PlaceFields)
        && workflow.allows(WorkflowAction::ChangeSignatories)
        && participants.any(|participant| Placing::Running.may_place(workflow, participant))
        && user.can(DocumentWorkflowPolicy::place_new_boxes, workflow).await?)
}

/// Which kind of placing `user` may do on `workflow`. A running one is placed only while someone
/// added since it started is still to decide. Anyone else is refused as for a draft: `409` once
/// it isn't one, `403` when they may not edit it.
pub async fn authorize_placing(user: &User, workflow: &DocumentWorkflow) -> laravel::Result<Placing> {
    if !workflow.allows(WorkflowAction::PlaceFields)
        && may_place_new_boxes(user, workflow, participants(workflow).await?.iter()).await?
    {
        return Ok(Placing::Running);
    }

    workflow.ensure_allows(WorkflowAction::PlaceFields)?;
    user.authorize(DocumentWorkflowPolicy::update, workflow).await?;

    Ok(Placing::Draft)
}

async fn participants(workflow: &DocumentWorkflow) -> laravel::Result<Vec<DocumentWorkflowParticipant>> {
    let level_ids = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowLevel::id)
        .await?;

    DocumentWorkflowParticipant::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .with(
            DocumentWorkflowParticipant::fields
                .query(|fields| fields.filter(DocumentWorkflowField::deleted_at.is_null())),
        )
        .get()
        .await
}

fn ensure_fields_are_placeable(fields: &[FieldInput], participant_ids: &[uuid::Uuid]) -> laravel::Result<()> {
    let participant_ids: HashSet<&uuid::Uuid> = participant_ids.iter().collect();
    let mut errors = InvalidInput::new();

    for (index, field) in fields.iter().enumerate() {
        if !participant_ids.contains(&field.participant_id) {
            errors.add(
                format!("fields.{index}.participant_id"),
                "Boxes can't be placed for this signatory.",
            );
        }

        if field.x + field.width > 1.0 + PAGE_EDGE_TOLERANCE {
            errors.add(
                format!("fields.{index}.width"),
                "The box runs past the right edge of the page.",
            );
        }

        if field.y + field.height > 1.0 + PAGE_EDGE_TOLERANCE {
            errors.add(
                format!("fields.{index}.height"),
                "The box runs past the bottom of the page.",
            );
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(())
}

async fn replace_fields(
    workflow: &DocumentWorkflow,
    actor: &User,
    placing: Placing,
    participant_ids: &[uuid::Uuid],
    fields: &[FieldInput],
) -> laravel::Result<Vec<DocumentWorkflowField>> {
    db::transaction(async |_| {
        // Checked again under the lock that starting takes, so boxes never change once it starts.
        DocumentWorkflow::scoped(workflow.tenant_id)
            .filter(DocumentWorkflow::id.eq(workflow.id))
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?
            .ensure_allows(placing.action())?;

        let before = box_counts(workflow.tenant_id, participant_ids).await?;

        // A draft has no decisions to preserve, so its boxes are replaced rather than soft-deleted.
        DocumentWorkflowField::scoped(workflow.tenant_id)
            .filter(DocumentWorkflowField::document_workflow_participant_id.is_in(participant_ids))
            .delete()
            .await?;

        let mut created = Vec::with_capacity(fields.len());

        for field in fields {
            created.push(
                create!(DocumentWorkflowField {
                    document_workflow_participant_id: field.participant_id,
                    tenant_id: workflow.tenant_id,
                    r#type: field.r#type,
                    page: field.page,
                    x: fraction(field.x)?,
                    y: fraction(field.y)?,
                    width: fraction(field.width)?,
                    height: fraction(field.height)?,
                    rotation: field.rotation,
                    required: field.required || field.r#type != WorkflowFieldType::Text,
                })
                .await?,
            );
        }

        record_placement(workflow, actor, participant_ids, &before).await?;
        if placing == Placing::Running {
            tell_who_can_sign_now(workflow, participant_ids, &before).await?;
        }

        Ok(created)
    })
    .await
}

async fn box_counts(
    tenant_id: uuid::Uuid,
    participant_ids: &[uuid::Uuid],
) -> laravel::Result<HashMap<uuid::Uuid, usize>> {
    let mut counts = HashMap::new();
    for participant_id in DocumentWorkflowField::scoped(tenant_id)
        .filter(DocumentWorkflowField::document_workflow_participant_id.is_in(participant_ids))
        .pluck(DocumentWorkflowField::document_workflow_participant_id)
        .await?
    {
        *counts.entry(participant_id).or_default() += 1;
    }

    Ok(counts)
}

/// A `workflow.fields_placed` entry: each signatory's boxes before and after, as they were
/// called then. Boxes can move without their count changing, so every save is recorded.
async fn record_placement(
    workflow: &DocumentWorkflow,
    actor: &User,
    participant_ids: &[uuid::Uuid],
    before: &HashMap<uuid::Uuid, usize>,
) -> laravel::Result<()> {
    let after = box_counts(workflow.tenant_id, participant_ids).await?;
    let participants = DocumentWorkflowParticipant::scoped(workflow.tenant_id)
        .filter(DocumentWorkflowParticipant::id.is_in(participant_ids))
        .with(DocumentWorkflowParticipant::user)
        .order_by(DocumentWorkflowParticipant::created_at.asc())
        .get()
        .await?;

    let boxes: Vec<_> = participants
        .iter()
        .map(|participant| {
            serde_json::json!({
                "name": participant.user.name,
                "email": participant.user.email,
                "from": before.get(&participant.id).copied().unwrap_or(0),
                "to": after.get(&participant.id).copied().unwrap_or(0),
            })
        })
        .collect();

    DocumentWorkflowAuditLog::record(
        workflow,
        actor,
        "workflow.fields_placed",
        Some(serde_json::json!({ "boxes": boxes })),
    )
    .await?;

    Ok(())
}

fn fraction(value: f64) -> laravel::Result<Decimal> {
    Ok(Decimal::try_from(value)
        .map_err(|_| laravel::abort(StatusCode::UNPROCESSABLE_ENTITY))?
        .round(7))
}

/// Tells signatories added to the active level that they can sign now that their first boxes
/// are placed.
async fn tell_who_can_sign_now(
    workflow: &DocumentWorkflow,
    participant_ids: &[uuid::Uuid],
    before: &HashMap<uuid::Uuid, usize>,
) -> laravel::Result<()> {
    let after = box_counts(workflow.tenant_id, participant_ids).await?;
    let Some(active) = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowLevel::status.eq(WorkflowLevelStatus::Active)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .first()
        .await?
    else {
        return Ok(());
    };

    let ready: Vec<uuid::Uuid> = DocumentWorkflowParticipant::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowParticipant::id.is_in(participant_ids)
                & DocumentWorkflowParticipant::document_workflow_level_id.eq(active.id),
        )
        .get()
        .await?
        .into_iter()
        .filter(|participant| !before.contains_key(&participant.id) && after.contains_key(&participant.id))
        .map(|participant| participant.user_id)
        .collect();
    if ready.is_empty() {
        return Ok(());
    }

    notify(
        workflow.tenant_id,
        &ready,
        Notification {
            r#type: NotificationType::SignatureRequested,
            title: "Your signature is needed".to_string(),
            body: format!(
                "Your signature boxes on “{}” are placed, so you can sign it now.",
                workflow.name
            ),
            path: Some(review_page::path(workflow)),
        },
    )
    .await
}
