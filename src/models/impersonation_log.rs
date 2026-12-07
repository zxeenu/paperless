use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::User;

/// One request made by `impersonator` while acting as `user`.
#[model]
pub struct ImpersonationLog {
    pub id: uuid::Uuid,
    pub tenant_id: Option<uuid::Uuid>,
    pub impersonator_id: uuid::Uuid,
    pub user_id: uuid::Uuid,

    pub method: String,
    pub path: String,
    #[column("query")]
    pub query_string: Option<String>,
    /// The matched route's pattern, such as `/workflows/{document_workflow}/start`.
    pub route: Option<String>,
    pub status: i32,

    pub ip_address: Option<String>,
    pub user_agent: Option<String>,

    pub created_at: Timestamp,

    #[belongs_to(foreign_key = "impersonator_id")]
    pub impersonator: BelongsTo<User>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
