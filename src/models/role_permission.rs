use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::{Permission, Role};

/// Grants a permission to everyone holding a role.
///
/// Tenant admins deactivate grants; only platform admins delete them.
#[tenant_owned]
#[model(hooks)]
pub struct RolePermission {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub role_id: uuid::Uuid,
    pub permission_id: uuid::Uuid,

    pub deactivated_at: Option<Timestamp>,
    pub deactivated_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub role: BelongsTo<Role>,
    #[belongs_to]
    pub permission: BelongsTo<Permission>,
}

impl Hooks for RolePermission {
    async fn creating(grant: &mut Draft<Self>) -> laravel::Result<()> {
        if grant.get(RolePermission::tenant_id).is_none()
            && let Some(&role_id) = grant.get(RolePermission::role_id)
        {
            // A grant takes its organization from its role, so this is how it learns it.
            let tenant_id = Role::unscoped().find_or_fail(role_id).await?.tenant_id;
            grant.set(RolePermission::tenant_id, tenant_id);
        }

        Ok(())
    }
}

#[factory(RolePermission)]
pub struct RolePermissionFactory;

impl RolePermissionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<RolePermission> {
        create!(RolePermission {
            role: Role::factory(),
            permission: Permission::factory(),
        })
    }
}
