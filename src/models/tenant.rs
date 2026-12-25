use laravel::auth::{Access, policy};
use laravel::db::{self, sqlx::types::uuid};
use laravel::feature::{HasFeatures, ScopeKey};
use laravel::http::StatusCode;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::model::{Faker, IntoCreate, create, factory};
use laravel::str;
use laravel::time::{Timestamp, tz};

use crate::http::handlers::organization_logo;
use crate::models::permission::allow_with;
use crate::models::{Document, DocumentKind, DocumentWorkflow, PermissionName, TaxCategory, TenantUser, User};

#[model]
pub struct Tenant {
    pub id: uuid::Uuid,

    pub name: String,
    pub slug: String,
    pub domain: String,
    /// An IANA timezone such as `Indian/Maldives`, for showing times as the organization reads
    /// them. Times are stored in UTC.
    pub timezone: String,
    /// Where it's taxed: an ISO 3166 country code, such as `MV`.
    #[default]
    pub region: String,
    /// As what kind of organization it's taxed.
    #[default]
    pub tax_category: TaxCategory,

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
    /// Every timezone an organization may choose, by IANA name, sorted.
    pub fn timezones() -> Vec<String> {
        let mut names: Vec<String> = tz::db().available().map(|name| name.to_string()).collect();
        names.sort();
        names
    }

    /// Whether `name` is one of [`Tenant::timezones`], exactly as written there.
    pub fn is_timezone(name: &str) -> bool {
        tz::db().available().any(|known| known.to_string() == name)
    }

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
            .map(|document_id| format!("{}?v={document_id}", organization_logo::show_action::path()))
    }

    /// Records a logo about to be uploaded straight to storage, as a `logo` document with no
    /// file yet. It becomes the organization's logo once storage has it and it's been checked
    /// (`listeners::logos`).
    pub async fn start_logo(&self, content_type: &str, size_bytes: i64, by: &User) -> laravel::Result<Document> {
        let extension = content_type.strip_prefix("image/").unwrap_or("png");
        let key = Document::storage_key_for(self.id, &format!("logos/{}.{extension}", str::uuid()))?;

        create!(Document {
            tenant_id: self.id,
            kind: DocumentKind::Logo,
            created_by_user_id: Some(by.id),
            storage_key: key,
            original_filename: format!("logo.{extension}"),
            content_type: content_type.to_string(),
            size_bytes: Some(size_bytes),
            sha256: None::<String>,
            upload_started: Timestamp::now(),
            upload_ended: None,
        })
        .await
    }

    /// Makes an uploaded, checked logo the organization's, retiring the one it had.
    pub async fn use_logo(&self, logo_document_id: uuid::Uuid, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        db::transaction(async |_| {
            let mut tenant = Tenant::query().lock_for_update().find_or_fail(self.id).await?;
            let previous = tenant.logo_document_id;

            tenant.update().logo_document_id(Some(logo_document_id)).await?;
            retire_logo(self.id, previous, by_user_id).await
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

            retire_logo(self.id, previous, by.id).await
        })
        .await
    }
}

async fn retire_logo(
    tenant_id: uuid::Uuid,
    logo_document_id: Option<uuid::Uuid>,
    by_user_id: uuid::Uuid,
) -> laravel::Result<()> {
    let Some(document_id) = logo_document_id else {
        return Ok(());
    };

    let logo = Document::scoped(tenant_id).find_or_fail(document_id).await?;

    if logo
        .versioned_update()
        .deleted_at(Some(laravel::now()))
        .deleted_by_user_id(Some(by_user_id))
        .await?
        == 0
    {
        laravel::abort!(StatusCode::CONFLICT, crate::tr!("organization.theLogoChangedWhile"));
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
            "organization.notAllowedToChangeDetails",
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
            timezone: "UTC",
        })
    }
}
