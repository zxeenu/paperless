//! A draft can start once every signatory has somewhere to sign.

use std::collections::{HashMap, HashSet};

use laravel::db::sqlx::types::uuid;

use crate::models::{DocumentWorkflowField, DocumentWorkflowLevel, DocumentWorkflowParticipant, WorkflowFieldType};

/// The boxes a signature fills: somewhere to sign. Date and text boxes go beside one.
pub const SIGNING_BOXES: [WorkflowFieldType; 2] = [WorkflowFieldType::Signature, WorkflowFieldType::Initials];

/// The names of the signatories who don't have a signature box yet, by workflow. Workflows
/// where everyone has a box are left out.
pub async fn signatories_without_boxes(
    tenant_id: uuid::Uuid,
    workflow_ids: &[uuid::Uuid],
) -> laravel::Result<HashMap<uuid::Uuid, Vec<String>>> {
    let levels = DocumentWorkflowLevel::scoped(tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.is_in(workflow_ids)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflowLevel::level.asc())
        .get()
        .await?;

    let level_ids: Vec<uuid::Uuid> = levels.iter().map(|level| level.id).collect();
    let workflow_of_level: HashMap<uuid::Uuid, uuid::Uuid> = levels
        .iter()
        .map(|level| (level.id, level.document_workflow_id))
        .collect();

    let participants = DocumentWorkflowParticipant::scoped(tenant_id)
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflowParticipant::created_at.asc())
        .with(DocumentWorkflowParticipant::user)
        .get()
        .await?;

    let participant_ids: Vec<uuid::Uuid> = participants.iter().map(|participant| participant.id).collect();

    let with_boxes: HashSet<uuid::Uuid> = DocumentWorkflowField::scoped(tenant_id)
        .filter(
            DocumentWorkflowField::document_workflow_participant_id.is_in(&participant_ids)
                & DocumentWorkflowField::r#type.is_in(SIGNING_BOXES)
                & DocumentWorkflowField::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowField::document_workflow_participant_id)
        .await?
        .into_iter()
        .collect();

    // Listed in level order, so the names read the way the workflow runs.
    let level_order: HashMap<uuid::Uuid, usize> =
        level_ids.iter().enumerate().map(|(index, id)| (*id, index)).collect();
    let mut waiting: Vec<&DocumentWorkflowParticipant> = participants
        .iter()
        .filter(|participant| !with_boxes.contains(&participant.id))
        .collect();
    waiting.sort_by_key(|participant| level_order[&participant.document_workflow_level_id]);

    let mut missing: HashMap<uuid::Uuid, Vec<String>> = HashMap::new();

    for participant in waiting {
        missing
            .entry(workflow_of_level[&participant.document_workflow_level_id])
            .or_default()
            .push(participant.user.name.clone());
    }

    Ok(missing)
}

/// "Aisha still needs a signature box", or the same for a few people at once.
pub fn describe_missing_boxes(names: &[String]) -> String {
    match names {
        [] => crate::tr!("workflows.boxes.everyoneHasOne"),
        [one] => crate::tr!("workflows.boxes.oneNeedsOne", name = one),
        [first, second] => crate::tr!("workflows.boxes.twoNeedThem", first = first, second = second),
        [first, second, rest @ ..] if rest.len() == 1 => {
            crate::tr!("workflows.boxes.twoAndOneOtherNeedThem", first = first, second = second)
        }
        [first, second, rest @ ..] => crate::tr!(
            "workflows.boxes.twoAndOthersNeedThem",
            first = first,
            second = second,
            others = rest.len()
        ),
    }
}
