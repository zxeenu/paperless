use laravel::auth::{Access, policy};
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::{Document, User};

#[tenant_owned]
#[model(hooks)]
pub struct UserSignatureDocument {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub document_id: uuid::Uuid,

    pub name: Option<String>,

    pub deleted_at: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub document: BelongsTo<Document>,
}

impl Hooks for UserSignatureDocument {
    async fn creating(signature: &mut Draft<Self>) -> laravel::Result<()> {
        if signature.get(UserSignatureDocument::tenant_id).is_none()
            && let Some(&document_id) = signature.get(UserSignatureDocument::document_id)
        {
            // A signature takes its organization from its document, so this is how it learns it.
            let tenant_id = Document::unscoped().find_or_fail(document_id).await?.tenant_id;
            signature.set(UserSignatureDocument::tenant_id, tenant_id);
        }

        Ok(())
    }
}

pub struct UserSignatureDocumentPolicy;

#[policy]
impl UserSignatureDocumentPolicy {
    /// A saved signature is shown only to the person it belongs to, and only while it's current.
    pub fn view(user: &User, signature: &UserSignatureDocument) -> Access {
        if signature.user_id == user.id && signature.deleted_at.is_none() {
            Access::allow()
        } else {
            Access::deny(crate::tr!("signatures.notYourSignature"))
        }
    }
}

#[factory(UserSignatureDocument)]
pub struct UserSignatureDocumentFactory;

impl UserSignatureDocumentFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<UserSignatureDocument> {
        create!(UserSignatureDocument {
            user: User::factory(),
            document: Document::factory(),
            name: Some("Signature"),
        })
    }
}
