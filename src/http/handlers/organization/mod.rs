pub mod alerts;
pub mod documents_page;
pub mod folders_page;
pub mod impersonation_logs_page;
pub mod notifications_page;
pub mod organization_page;
pub mod plan_page;
pub mod workflows_page;

use laravel::db::sqlx::types::uuid;
use serde::Serialize;

use crate::models::User;

/// Someone who owns documents or workflows, as the organization's lists show them.
#[derive(Serialize, schemars::JsonSchema)]
pub struct Owner {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
}

impl From<&User> for Owner {
    fn from(user: &User) -> Self {
        Owner {
            id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
        }
    }
}

/// The organization's members, alphabetically, to filter its lists by owner or choose whose
/// notifications to see.
pub(crate) async fn owner_options(tenant_id: uuid::Uuid) -> laravel::Result<Vec<Owner>> {
    Ok(User::members_of(tenant_id).await?.iter().map(Owner::from).collect())
}
