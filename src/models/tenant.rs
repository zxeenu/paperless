use laravel::auth::{Access, policy};
use laravel::db::{self, sqlx::types::uuid};
use laravel::feature::{HasFeatures, ScopeKey};
use laravel::http::StatusCode;
use laravel::http::UploadedFile;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::model::{Faker, IntoCreate, create, factory};
use laravel::storage;
use laravel::str;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::permission::allow_with;
use crate::models::{Document, DocumentKind, DocumentWorkflow, PermissionName, TenantUser, User};

#[model]
pub struct Tenant {
    pub id: uuid::Uuid,

    pub name: String,
    pub slug: String,
    pub domain: String,

    /// The document holding the organization's logo. Served by `GET /organization/logo`.
    pub logo_document_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub logo_document: BelongsTo<Option<Document>>,

    #[has_many]
    pub memberships: HasMany<TenantUser>,
    #[has_many]
    pub documents: HasMany<Document>,
    #[has_many]
    pub workflows: HasMany<DocumentWorkflow>,
}

impl Tenant {
    /// The organization at `host`, if one is served there.
    pub async fn for_host(host: &str) -> laravel::Result<Option<Tenant>> {
        Tenant::query()
            .filter(Tenant::domain.eq(host.to_lowercase()))
            .first()
            .await
    }

    /// Where pages load the logo from. Every upload is a new document, so the URL changes with
    /// it and browsers never keep showing a replaced logo.
    pub fn logo_url(&self) -> Option<String> {
        self.logo_document_id
            .map(|document_id| format!("/organization/logo?v={document_id}"))
    }

    /// Makes `file` the organization's logo, kept as a `logo` document. The previous logo's
    /// document is soft-deleted.
    pub async fn replace_logo(&self, file: &UploadedFile, by: &User) -> laravel::Result<()> {
        let bytes = file.bytes().await?;
        let sha256 = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let extension = file.extension().unwrap_or("png");
        let content_type = file.content_type().unwrap_or("image/png").to_string();
        let key = Document::storage_key_for(self.id, &format!("logos/{}.{extension}", str::uuid()));

        storage::put(&key, bytes.clone()).await?;

        db::transaction(async |_| {
            let mut tenant = Tenant::query().lock_for_update().find_or_fail(self.id).await?;

            let logo = create!(Document {
                tenant_id: tenant.id,
                kind: DocumentKind::Logo,
                created_by_user_id: Some(by.id),
                storage_key: key.clone(),
                original_filename: format!("logo.{extension}"),
                content_type: content_type.clone(),
                size_bytes: Some(bytes.len() as i64),
                sha256: Some(sha256.clone()),
                upload_started: Timestamp::now(),
                upload_ended: Some(Timestamp::now()),
            })
            .await?;

            let previous = tenant.logo_document_id;
            tenant.update().logo_document_id(Some(logo.id)).await?;
            retire_logo(previous, by).await
        })
        .await
    }

    /// Takes the organization's logo away, soft-deleting its document.
    pub async fn remove_logo(&self, by: &User) -> laravel::Result<()> {
        db::transaction(async |_| {
            let mut tenant = Tenant::query().lock_for_update().find_or_fail(self.id).await?;
            let previous = tenant.logo_document_id;

            if previous.is_some() {
                tenant.update().logo_document_id(None::<uuid::Uuid>).await?;
            }

            retire_logo(previous, by).await
        })
        .await
    }
}

async fn retire_logo(logo_document_id: Option<uuid::Uuid>, by: &User) -> laravel::Result<()> {
    let Some(document_id) = logo_document_id else {
        return Ok(());
    };

    let logo = Document::find_or_fail(document_id).await?;

    if logo
        .versioned_update()
        .deleted_at(Some(laravel::now()))
        .deleted_by_user_id(Some(by.id))
        .await?
        == 0
    {
        laravel::abort!(
            StatusCode::CONFLICT,
            "The logo changed while it was being replaced. Try again."
        );
    }

    Ok(())
}

pub struct TenantPolicy;

/// Organizations get their own feature flags, for features rolled out to some organizations first.
impl HasFeatures for Tenant {
    fn feature_key(&self) -> ScopeKey {
        ScopeKey::new("Tenant", self.id)
    }
}

#[policy]
impl TenantPolicy {
    /// Changing the organization's own details, such as its logo, in the current tenant.
    pub async fn manage(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ManageOrganization,
            "You aren't allowed to change the organization's details.",
        )
        .await
    }
}

#[factory(Tenant)]
pub struct TenantFactory;

impl TenantFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Tenant> {
        let slug = fake.unique().slug();

        create!(Tenant {
            name: fake.company(),
            slug: slug.clone(),
            domain: format!("{slug}.test"),
        })
    }
}
