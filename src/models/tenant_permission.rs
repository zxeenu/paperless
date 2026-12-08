use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::{Permission, PermissionName, Role, Tenant};

/// A permission a platform admin allows an organization to use in its roles and grants.
#[tenant_owned]
#[model]
pub struct TenantPermission {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub permission_id: uuid::Uuid,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub permission: BelongsTo<Permission>,
}

impl TenantPermission {
    /// The permissions the organization may use, in [`PermissionName::ALL`] order.
    pub async fn allowed(tenant_id: uuid::Uuid) -> laravel::Result<Vec<PermissionName>> {
        let permission_ids = TenantPermission::query()
            .filter(TenantPermission::tenant_id.eq(tenant_id) & TenantPermission::deleted_at.is_null())
            .pluck(TenantPermission::permission_id)
            .await?;

        let names = Permission::query()
            .filter(Permission::id.is_in(&permission_ids))
            .pluck(Permission::name)
            .await?;

        Ok(PermissionName::ALL
            .into_iter()
            .filter(|name| names.contains(name))
            .collect())
    }

    /// Makes the organization allowed exactly `names`: missing ones are added, and the rest are
    /// deleted by `by_user_id`. Its Admin role then grants exactly these.
    pub async fn sync(
        tenant_id: uuid::Uuid,
        names: &[PermissionName],
        by_user_id: Option<uuid::Uuid>,
    ) -> laravel::Result<()> {
        let wanted = Permission::query()
            .filter(Permission::name.is_in(names.iter().copied()))
            .get()
            .await?;
        let current = TenantPermission::query()
            .filter(TenantPermission::tenant_id.eq(tenant_id) & TenantPermission::deleted_at.is_null())
            .get()
            .await?;

        for mut allowance in current.iter().cloned() {
            if !wanted.iter().any(|permission| permission.id == allowance.permission_id) {
                allowance
                    .update()
                    .deleted_at(Some(laravel::now().timestamp()))
                    .deleted_by_user_id(by_user_id)
                    .await?;
            }
        }

        for permission in wanted {
            if !current.iter().any(|allowance| allowance.permission_id == permission.id) {
                create!(TenantPermission {
                    tenant_id: tenant_id,
                    permission_id: permission.id,
                })
                .await?;
            }
        }

        Role::sync_admin(tenant_id, by_user_id).await
    }
}

#[factory(TenantPermission)]
pub struct TenantPermissionFactory;

impl TenantPermissionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<TenantPermission> {
        create!(TenantPermission {
            tenant: Tenant::factory(),
            permission: Permission::factory(),
        })
    }
}
