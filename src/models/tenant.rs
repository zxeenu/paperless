use laravel::db::sqlx::types::uuid;
use laravel::model::{Faker, IntoCreate, create, factory};
use laravel::model::{HasMany, model};
use laravel::time::Timestamp;

use crate::models::{Document, DocumentWorkflow, TenantUser};

#[model]
pub struct Tenant {
    pub id: uuid::Uuid,

    pub name: String,
    pub slug: String,
    pub domain: String,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub memberships: HasMany<TenantUser>,
    #[has_many]
    pub documents: HasMany<Document>,
    #[has_many]
    pub workflows: HasMany<DocumentWorkflow>,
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
