use laravel::db::sqlx::types::uuid;
use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct TenantUser {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub role: String,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
