//! Electronic signatures: a signatory approves by signing every box placed for them with their
//! saved signature, and filling in their text boxes.

use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::model::create;
use serde::Serialize;

use crate::http::handlers::signatures::saved::{SavedSignature, saved_signature};
use crate::http::handlers::workflows::readiness::SIGNING_BOXES;
use crate::models::TenantOwned;
use crate::models::{
    Document, DocumentWorkflow, DocumentWorkflowField, DocumentWorkflowFieldValue, DocumentWorkflowParticipant,
    UserSignatureDocument, WorkflowFieldType,
};
use crate::text;

/// The most a text box takes, in characters. It's one line, shrunk to fit its box.
pub const MAX_TEXT_CHARS: usize = 200;

/// What a signatory typed into one of their text boxes, as the audit log records it.
#[derive(Serialize)]
pub struct Typed {
    pub page: i32,
    pub value: String,
}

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
    /// Whether a text box must be filled in to approve.
    pub required: bool,
}

pub async fn review(participant: &DocumentWorkflowParticipant) -> laravel::Result<ElectronicSignatureReview> {
    let fields = DocumentWorkflowField::scoped(participant.tenant_id)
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
            required: field.required,
        })
        .collect();

    Ok(ElectronicSignatureReview {
        fields,
        saved_signature: saved_signature(participant.tenant_id, participant.user_id).await?,
    })
}

/// Signs with the signatory's saved signature, keeping its hash so the signed copy can later be
/// checked against exactly the image they approved with, and keeps what they typed into their
/// text boxes (`texts`, by box), which the signed copy shows in them.
pub async fn approve(
    _workflow: &DocumentWorkflow,
    participant: &DocumentWorkflowParticipant,
    texts: &[(uuid::Uuid, String)],
) -> laravel::Result<Vec<Typed>> {
    // Someone added while it runs has none until they're placed, and a signature needs a place.
    let has_a_box = DocumentWorkflowField::scoped(participant.tenant_id)
        .filter(
            DocumentWorkflowField::document_workflow_participant_id.eq(participant.id)
                & DocumentWorkflowField::r#type.is_in(SIGNING_BOXES),
        )
        .exists()
        .await?;
    if !has_a_box {
        laravel::abort!(
            StatusCode::CONFLICT,
            "Your signature boxes haven't been placed yet. The workflow's creator or whoever added you places them."
        );
    }

    let signature = UserSignatureDocument::scoped(participant.tenant_id)
        .filter(UserSignatureDocument::user_id.eq(participant.user_id) & UserSignatureDocument::deleted_at.is_null())
        .order_by(UserSignatureDocument::created_at.desc())
        .first()
        .await?
        .ok_or_else(|| laravel::abort_with(StatusCode::UNPROCESSABLE_ENTITY, "Save your signature before signing."))?;

    let typed = keep_texts(participant, texts).await?;

    // The signed copy checks the image against this hash, so it must be the signatory's own, in
    // this organization's folder.
    // Checked below, so a signature in another organization fails loudly.
    let image = Document::unscoped().find_or_fail(signature.document_id).await?;
    image.ensure_belongs_to(participant.tenant_id)?;
    image.ensure_stored_in_its_folder()?;

    DocumentWorkflowParticipant::scoped(participant.tenant_id)
        .filter(DocumentWorkflowParticipant::id.eq(participant.id))
        .update()
        .user_signature_document_id(Some(signature.id))
        .user_signature_sha256(image.sha256)
        .await?;

    Ok(typed)
}

/// Saves what was typed into each of the signatory's text boxes, one line each, refusing text
/// for a box that isn't one of theirs, text that's too long, and an empty required box.
async fn keep_texts(
    participant: &DocumentWorkflowParticipant,
    texts: &[(uuid::Uuid, String)],
) -> laravel::Result<Vec<Typed>> {
    let boxes = DocumentWorkflowField::scoped(participant.tenant_id)
        .filter(
            DocumentWorkflowField::document_workflow_participant_id.eq(participant.id)
                & DocumentWorkflowField::r#type.eq(WorkflowFieldType::Text)
                & DocumentWorkflowField::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflowField::page.asc())
        .order_by(DocumentWorkflowField::y.asc())
        .order_by(DocumentWorkflowField::x.asc())
        .get()
        .await?;

    if texts.iter().any(|(id, _)| !boxes.iter().any(|field| field.id == *id)) {
        laravel::abort!(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Some of that text is for a box that isn't yours. Reload the page and try again."
        );
    }

    let mut typed = Vec::new();
    for field in &boxes {
        let value = texts
            .iter()
            .find(|(id, _)| *id == field.id)
            .map(|(_, value)| text::clean_line(value))
            .unwrap_or_default();
        if value.chars().count() > MAX_TEXT_CHARS {
            laravel::abort!(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("Keep each text box to {MAX_TEXT_CHARS} characters.")
            );
        }
        if value.is_empty() {
            if field.required {
                laravel::abort!(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "Fill in every text box before signing."
                );
            }
            continue;
        }

        create!(DocumentWorkflowFieldValue {
            document_workflow_field_id: field.id,
            value: value.clone(),
        })
        .await?;
        typed.push(Typed {
            page: field.page,
            value,
        });
    }

    Ok(typed)
}
