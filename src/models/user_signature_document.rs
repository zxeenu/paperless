use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Document, User};

#[model]
pub struct UserSignatureDocument {
    pub id: uuid::Uuid,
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
