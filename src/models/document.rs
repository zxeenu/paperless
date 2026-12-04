use laravel::db::sqlx::types::uuid;
use laravel::model::{Draft, Hooks, model};
use laravel::time::Timestamp;

use crate::tenancy::current_tenant_id;

#[model(hooks)]
pub struct Document {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub storage_key: String,
    pub original_filename: String,
    pub content_type: String,
    pub upload_started: Timestamp,
    pub upload_ended: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Hooks for Document {
    async fn creating(document: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(tenant_id) = current_tenant_id() {
            document.set(Document::tenant_id, tenant_id);
        }

        Ok(())
    }
}
