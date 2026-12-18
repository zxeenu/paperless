use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Hooks, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::DocumentWorkflowField;

/// What a signatory filled one of their boxes with when they approved: for now, the text typed
/// into a text box. One per box, written once.
#[tenant_owned]
#[model(hooks)]
pub struct DocumentWorkflowFieldValue {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub document_workflow_field_id: uuid::Uuid,

    pub value: String,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub document_workflow_field: BelongsTo<DocumentWorkflowField>,
}

impl Hooks for DocumentWorkflowFieldValue {
    async fn creating(value: &mut Draft<Self>) -> laravel::Result<()> {
        if value.get(DocumentWorkflowFieldValue::tenant_id).is_none()
            && let Some(&field_id) = value.get(DocumentWorkflowFieldValue::document_workflow_field_id)
        {
            // A value takes its organization from its box, so this is how it learns it.
            let tenant_id = DocumentWorkflowField::unscoped()
                .find_or_fail(field_id)
                .await?
                .tenant_id;
            value.set(DocumentWorkflowFieldValue::tenant_id, tenant_id);
        }

        Ok(())
    }
}
