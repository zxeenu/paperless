use laravel::db::sqlx::types::uuid;
use laravel::model::model;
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
