use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use laravel::model::Relation as _;
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use super::fields_update_action::{Placing, authorize_placing};
use crate::billing::CurrentPlan;
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::User;
use crate::models::{
    DocumentWorkflow, DocumentWorkflowField, DocumentWorkflowLevel, DocumentWorkflowParticipant, WorkflowFieldType,
};

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlacementWorkflow {
    pub id: uuid::Uuid,
    pub name: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlacementDocument {
    pub id: uuid::Uuid,
    pub original_filename: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlacementLevel {
    pub id: uuid::Uuid,
    pub name: String,
    pub participants: Vec<PlacementParticipant>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlacementParticipant {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub name: String,
    pub email: String,
    /// Whether their boxes can be placed now: always in a draft; while it runs, only for
    /// signatories added after it started who haven't decided.
    pub editable: bool,
}

/// A signature box, positioned and sized as fractions (0–1) of its page.
#[derive(Serialize, schemars::JsonSchema)]
pub struct PlacementField {
    pub id: uuid::Uuid,
    pub participant_id: uuid::Uuid,
    pub page: i32,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: i16,
    pub r#type: WorkflowFieldType,
    /// Whether a text box must be filled in to approve.
    pub required: bool,
}

impl From<&DocumentWorkflowField> for PlacementField {
    fn from(field: &DocumentWorkflowField) -> Self {
        Self {
            id: field.id,
            participant_id: field.document_workflow_participant_id,
            page: field.page,
            x: field.x.to_f64().unwrap_or_default(),
            y: field.y.to_f64().unwrap_or_default(),
            width: field.width.to_f64().unwrap_or_default(),
            height: field.height.to_f64().unwrap_or_default(),
            r#type: field.r#type,
            required: field.required,
            rotation: field.rotation,
        }
    }
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignaturePlacementPageProps {
    pub workflow: PlacementWorkflow,
    pub document: PlacementDocument,
    pub levels: Vec<PlacementLevel>,
    pub fields: Vec<PlacementField>,
    /// Whether it's already running, so only the boxes of signatories added since can change.
    pub running: bool,
    /// Why the plan won't let it start now, if it won't.
    pub start_blocked: Option<String>,
}

/// Where the signatories' boxes are placed on the PDF. Only whoever may place them (see
/// `authorize_placing`).
#[get(
    path = "/workflows/{document_workflow}/signature-placement",
    group = Web,
    props = SignaturePlacementPageProps,
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    plan: CurrentPlan,
    Bound(mut workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<Page> {
    let placing = authorize_placing(&user, &workflow).await?;

    workflow
        .load((
            DocumentWorkflow::original_document,
            DocumentWorkflow::levels
                .query(|levels| {
                    levels
                        .filter(DocumentWorkflowLevel::deleted_at.is_null())
                        .order_by(DocumentWorkflowLevel::level.asc())
                })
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
                ),
        ))
        .await?;

    let fields = workflow
        .levels
        .iter()
        .flat_map(|level| &level.participants)
        .flat_map(|participant| &participant.fields)
        .map(PlacementField::from)
        .collect();

    let levels = workflow
        .levels
        .iter()
        .map(|level| PlacementLevel {
            id: level.id,
            name: level.display_name(),
            participants: level
                .participants
                .iter()
                .map(|participant| PlacementParticipant {
                    id: participant.id,
                    user_id: participant.user_id,
                    name: participant.user.name.clone(),
                    email: participant.user.email.clone(),
                    editable: placing.may_place(&workflow, participant),
                })
                .collect(),
        })
        .collect();

    let start_blocked = match placing {
        Placing::Running => None,
        _ => plan.start_blocked(workflow.r#type).await?,
    };

    Ok(inertia::render(
        "Workflows/SignaturePlacement",
        SignaturePlacementPageProps {
            workflow: PlacementWorkflow {
                id: workflow.id,
                name: workflow.name.clone(),
            },
            document: PlacementDocument {
                id: workflow.original_document.id,
                original_filename: workflow.original_document.original_filename.clone(),
            },
            levels,
            fields,
            running: placing == Placing::Running,
            start_blocked,
        },
    ))
}
