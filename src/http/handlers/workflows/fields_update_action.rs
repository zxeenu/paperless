use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use std::collections::HashSet;

use laravel::db::{self, sqlx::types::uuid};
use laravel::http::Json;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::routing::Bound;
use laravel::validation::{InvalidInput, ValidRequest, Validate};
use route_macros::put;
use serde::{Deserialize, Serialize};

use super::signature_placement_page::PlacementField;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::User;
use crate::models::{
    DocumentWorkflow, DocumentWorkflowField, DocumentWorkflowLevel, DocumentWorkflowParticipant,
    DocumentWorkflowPolicy, WorkflowAction, WorkflowFieldType,
};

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
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct UpdateFieldsResponse {
    pub fields: Vec<PlacementField>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Message>,
}

/// Replaces the signature boxes of a draft workflow.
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
    user.authorize(DocumentWorkflowPolicy::update, &workflow).await?;

    workflow.ensure_allows(WorkflowAction::PlaceFields)?;

    let participant_ids = participant_ids(&workflow).await?;

    ensure_fields_are_placeable(&request.fields, &participant_ids)?;

    let fields = replace_fields(&workflow, &participant_ids, &request.fields).await?;

    Ok(Json(UpdateFieldsResponse {
        fields: fields.iter().map(PlacementField::from).collect(),
        message: Some(Message::info("Signature placement saved.")),
    }))
}

async fn participant_ids(workflow: &DocumentWorkflow) -> laravel::Result<Vec<uuid::Uuid>> {
    let level_ids = DocumentWorkflowLevel::query()
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowLevel::id)
        .await?;

    DocumentWorkflowParticipant::query()
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowParticipant::id)
        .await
}

fn ensure_fields_are_placeable(fields: &[FieldInput], participant_ids: &[uuid::Uuid]) -> laravel::Result<()> {
    let participant_ids: HashSet<&uuid::Uuid> = participant_ids.iter().collect();
    let mut errors = InvalidInput::new();

    for (index, field) in fields.iter().enumerate() {
        if !participant_ids.contains(&field.participant_id) {
            errors.add(
                format!("fields.{index}.participant_id"),
                "This signatory is not part of the workflow.",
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
    participant_ids: &[uuid::Uuid],
    fields: &[FieldInput],
) -> laravel::Result<Vec<DocumentWorkflowField>> {
    db::transaction(async |_| {
        // Checked again under the lock that starting takes, so boxes never change once it starts.
        DocumentWorkflow::query()
            .filter(DocumentWorkflow::id.eq(workflow.id))
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?
            .ensure_allows(WorkflowAction::PlaceFields)?;

        // A draft has no decisions to preserve, so its boxes are replaced rather than soft-deleted.
        DocumentWorkflowField::query()
            .filter(DocumentWorkflowField::document_workflow_participant_id.is_in(participant_ids))
            .delete()
            .await?;

        let mut created = Vec::with_capacity(fields.len());

        for field in fields {
            created.push(
                create!(DocumentWorkflowField {
                    document_workflow_participant_id: field.participant_id,
                    tenant_id: workflow.tenant_id,
                    r#type: WorkflowFieldType::Signature,
                    page: field.page,
                    x: fraction(field.x)?,
                    y: fraction(field.y)?,
                    width: fraction(field.width)?,
                    height: fraction(field.height)?,
                    rotation: field.rotation,
                })
                .await?,
            );
        }

        Ok(created)
    })
    .await
}

fn fraction(value: f64) -> laravel::Result<Decimal> {
    Ok(Decimal::try_from(value)
        .map_err(|_| laravel::abort(StatusCode::UNPROCESSABLE_ENTITY))?
        .round(7))
}
