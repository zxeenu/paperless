use laravel::db::sqlx::types::uuid;
use laravel::model::model;
use laravel::model::{Faker, IntoCreate, create, factory};
use laravel::time::Timestamp;

#[model]
pub struct Tenant {
    pub id: uuid::Uuid,

    pub name: String,
    pub slug: String,
    pub domain: String,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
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
