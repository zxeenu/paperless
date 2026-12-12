use laravel::auth::{Access, policy};
use laravel::db::sqlx::types::uuid;
use laravel::model::model;
use laravel::time::Timestamp;

use crate::models::permission::allow_with;
use crate::models::{PermissionName, User};

/// One request made by `impersonator` while acting as `user`.
#[model]
pub struct ImpersonationLog {
    pub id: uuid::Uuid,
    pub tenant_id: Option<uuid::Uuid>,
    pub impersonator_id: uuid::Uuid,
    pub user_id: uuid::Uuid,

    /// As they were called then, since names and emails change.
    pub impersonator_name: String,
    pub impersonator_email: String,
    pub user_name: String,
    pub user_email: String,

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
}

pub struct ImpersonationLogPolicy;

#[policy]
impl ImpersonationLogPolicy {
    /// Seeing every request made while impersonating in the current tenant.
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ViewImpersonationLogs,
            "You aren't allowed to see the impersonation logs.",
        )
        .await
    }
}
