//! Electronic signatures: a signatory approves by signing every box placed for them with their
//! saved signature.

use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use serde::Serialize;

use crate::http::handlers::signatures::saved::{SavedSignature, saved_signature};
use crate::models::{
    Document, DocumentWorkflow, DocumentWorkflowField, DocumentWorkflowParticipant, UserSignatureDocument,
    WorkflowFieldType,
};

/// What a signatory reviews before signing.
#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct ElectronicSignatureReview {
    /// The boxes placed for the signatory, which their signature fills.
    pub fields: Vec<ReviewField>,
    /// What they'll sign with; they can't approve without one.
    pub saved_signature: Option<SavedSignature>,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct ReviewField {
    pub id: uuid::Uuid,
    pub r#type: WorkflowFieldType,
    pub page: i32,
    /// Position and size as fractions of the page.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

pub async fn review(participant: &DocumentWorkflowParticipant) -> laravel::Result<ElectronicSignatureReview> {
    let fields = DocumentWorkflowField::query()
        .filter(
            DocumentWorkflowField::document_workflow_participant_id.eq(participant.id)
                & DocumentWorkflowField::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflowField::page.asc())
        .get()
        .await?
        .into_iter()
        .map(|field| ReviewField {
            id: field.id,
            r#type: field.r#type,
            page: field.page,
            x: field.x.to_f64().unwrap_or_default(),
            y: field.y.to_f64().unwrap_or_default(),
            width: field.width.to_f64().unwrap_or_default(),
            height: field.height.to_f64().unwrap_or_default(),
        })
        .collect();

    Ok(ElectronicSignatureReview {
        fields,
        saved_signature: saved_signature(participant.tenant_id, participant.user_id).await?,
    })
}

/// Signs with the signatory's saved signature, keeping its hash so the signed copy can later be
/// checked against exactly the image they approved with.
pub async fn approve(_workflow: &DocumentWorkflow, participant: &DocumentWorkflowParticipant) -> laravel::Result<()> {
    // Someone added while it runs has none until they're placed, and a signature needs a place.
    let has_a_box = DocumentWorkflowField::query()
        .filter(DocumentWorkflowField::document_workflow_participant_id.eq(participant.id))
        .exists()
        .await?;
    if !has_a_box {
        laravel::abort!(
            StatusCode::CONFLICT,
            "Your signature boxes haven't been placed yet. The workflow's creator or whoever added you places them."
        );
    }

    let signature = UserSignatureDocument::query()
        .filter(
            UserSignatureDocument::tenant_id.eq(participant.tenant_id)
                & UserSignatureDocument::user_id.eq(participant.user_id)
                & UserSignatureDocument::deleted_at.is_null(),
        )
        .order_by(UserSignatureDocument::created_at.desc())
        .first()
        .await?
        .ok_or_else(|| laravel::abort_with(StatusCode::UNPROCESSABLE_ENTITY, "Save your signature before signing."))?;

    let image = Document::find_or_fail(signature.document_id).await?;

    DocumentWorkflowParticipant::query()
        .filter(DocumentWorkflowParticipant::id.eq(participant.id))
        .update()
        .user_signature_document_id(Some(signature.id))
        .user_signature_sha256(image.sha256)
        .await?;

    Ok(())
}
