use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, HasMany, HasOne, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::document_workflow::signs_in_any;
use crate::models::{DocumentWorkflow, Tenant, User};
use crate::tenancy::current_tenant_id;
use model_macros::{tenant_owned, versioned};
use serde::{Deserialize, Serialize};

/// What a stored file is for. Signatures live beside documents but never appear among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    Document,
    Signature,
}

#[tenant_owned]
#[versioned]
#[model(hooks)]
pub struct Document {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,

    pub created_by_user_id: Option<uuid::Uuid>,

    #[default]
    pub kind: DocumentKind,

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

    #[default]
    pub version: i64,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub created_by_user: BelongsTo<Option<User>>,

    #[has_many(foreign_key = "original_document_id")]
    pub workflows: HasMany<DocumentWorkflow>,
    #[has_one(foreign_key = "signed_document_id")]
    pub signed_workflow: HasOne<Option<DocumentWorkflow>>,
}

#[versioned]
impl Hooks for Document {
    async fn creating(document: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(tenant_id) = current_tenant_id() {
            document.set(Document::tenant_id, tenant_id);
        }

        Ok(())
    }
}

impl Document {
    /// Renames the document unless someone else changed it since it was loaded.
    ///
    /// Returns `false` when the stored version no longer matches.
    /// Signatures are personal; routes for documents treat them as if they didn't exist.
    pub fn ensure_is_document(&self) -> laravel::Result<()> {
        laravel::abort_if(self.kind != DocumentKind::Document, 404)
    }

    pub fn is_uploaded_by(&self, user_id: uuid::Uuid) -> bool {
        self.created_by_user_id == Some(user_id)
    }

    /// Whether the user uploaded the document, or started or signs in a workflow on it.
    /// Policies will widen this, such as for department heads.
    pub async fn involves(&self, user_id: uuid::Uuid) -> laravel::Result<bool> {
        if self.is_uploaded_by(user_id) {
            return Ok(true);
        }

        let workflows = DocumentWorkflow::query()
            .filter(DocumentWorkflow::original_document_id.eq(self.id) & DocumentWorkflow::deleted_at.is_null())
            .get()
            .await?;

        if workflows.iter().any(|workflow| workflow.is_started_by(user_id)) {
            return Ok(true);
        }

        let workflow_ids: Vec<uuid::Uuid> = workflows.iter().map(|workflow| workflow.id).collect();

        signs_in_any(&workflow_ids, user_id).await
    }

    pub async fn rename(&self, original_filename: String) -> laravel::Result<bool> {
        Ok(self.versioned_update().original_filename(original_filename).await? > 0)
    }
}

#[factory(Document)]
pub struct DocumentFactory;

impl DocumentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Document> {
        create!(Document {
            tenant: Tenant::factory(),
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

    pub fn uploaded_by(self, user_id: uuid::Uuid) -> Self {
        self.state(move |document, _| document.created_by_user_id(Some(user_id)))
    }

    pub fn incomplete(self) -> Self {
        self.state(|document, _| document.upload_ended(None::<Timestamp>))
    }
}
