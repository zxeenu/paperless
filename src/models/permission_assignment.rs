use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::{Permission, Tenant, User};
use crate::tenancy::current_tenant_id;

/// Grants a permission to one user within a tenant, outside any role.
///
/// Tenant admins deactivate grants; only platform admins delete them.
#[tenant_owned]
#[model(hooks, table = "user_permissions")]
pub struct PermissionAssignment {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub permission_id: uuid::Uuid,

    /// When the grant lapses; `None` keeps it until it is deactivated or deleted.
    pub expires_at: Option<Timestamp>,

    pub deactivated_at: Option<Timestamp>,
    pub deactivated_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub permission: BelongsTo<Permission>,
}

impl Hooks for PermissionAssignment {
    async fn creating(grant: &mut Draft<Self>) -> laravel::Result<()> {
        if grant.get(PermissionAssignment::tenant_id).is_none()
            && let Some(tenant_id) = current_tenant_id()
        {
            grant.set(PermissionAssignment::tenant_id, tenant_id);
        }

        Ok(())
    }
}

#[factory(PermissionAssignment)]
pub struct PermissionAssignmentFactory;

impl PermissionAssignmentFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<PermissionAssignment> {
        create!(PermissionAssignment {
            tenant: Tenant::factory(),
            user: User::factory(),
            permission: Permission::factory(),
        })
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |grant, _| grant.tenant_id(tenant_id))
    }
}
