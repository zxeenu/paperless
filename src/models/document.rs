use laravel::db::sqlx::types::uuid;
use laravel::model::{Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::tenancy::current_tenant_id;

#[model(hooks)]
pub struct Document {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,

    pub created_by_user_id: Option<uuid::Uuid>,

    pub storage_key: String,
    pub original_filename: String,
    pub content_type: String,
    pub size_bytes: Option<i64>,
    pub sha256: Option<String>,

    pub upload_started: Timestamp,
    pub upload_ended: Option<Timestamp>,

    pub deactivated_at: Option<Timestamp>,
    pub deactivated_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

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

#[factory(Document)]
pub struct DocumentFactory;

impl DocumentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Document> {
        create!(Document {
            tenant_id: fake.uuid(),
            storage_key: format!("documents/{}", fake.uuid()),
            original_filename: "document.pdf",
            content_type: "application/pdf",
            size_bytes: None::<i64>,
            sha256: None::<String>,
            upload_started: laravel::now(),
            upload_ended: Some(laravel::now()),
        })
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |document, _| document.tenant_id(tenant_id))
    }

    pub fn incomplete(self) -> Self {
        self.state(|document, _| document.upload_ended(None::<Timestamp>))
    }
}
