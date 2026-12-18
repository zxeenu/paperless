use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::{Role, User};

/// Gives a user a role within the role's tenant.
///
/// Tenant admins deactivate assignments; only platform admins delete them.
#[tenant_owned]
#[model(hooks, table = "user_roles")]
pub struct RoleAssignment {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub role_id: uuid::Uuid,

    /// When the grant lapses; `None` keeps it until it is deactivated or deleted.
    pub expires_at: Option<Timestamp>,

    pub deactivated_at: Option<Timestamp>,
    pub deactivated_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub role: BelongsTo<Role>,
}

impl Hooks for RoleAssignment {
    async fn creating(assignment: &mut Draft<Self>) -> laravel::Result<()> {
        if assignment.get(RoleAssignment::tenant_id).is_none()
            && let Some(&role_id) = assignment.get(RoleAssignment::role_id)
        {
            // An assignment takes its organization from its role, so this is how it learns it.
            let tenant_id = Role::unscoped().find_or_fail(role_id).await?.tenant_id;
            assignment.set(RoleAssignment::tenant_id, tenant_id);
        }

        Ok(())
    }
}

#[factory(RoleAssignment)]
pub struct RoleAssignmentFactory;

impl RoleAssignmentFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<RoleAssignment> {
        create!(RoleAssignment {
            user: User::factory(),
            role: Role::factory(),
        })
    }
}
