use laravel::context;
use laravel::db::sqlx::types::uuid;

pub fn current_tenant_id() -> Option<uuid::Uuid> {
    context::get_hidden("tenant_id")
}
