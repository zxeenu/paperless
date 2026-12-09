use laravel::db::{self, sqlx::types::uuid};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{
    FolderShare, GroupMember, GroupShareGrant, PermissionAssignment, Role, RoleAssignment, Tenant, User,
};

#[model]
pub struct TenantUser {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub role: String,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl TenantUser {
    pub async fn is_member(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<bool> {
        TenantUser::query()
            .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.eq(user_id))
            .exists()
            .await
    }

    /// Removes the user from the organization. Their roles and direct grants there are
    /// deactivated by `by_user_id`, not deleted, so they come back switched off if the user is
    /// added again. They leave its groups, lose their grants to share with them, and folders
    /// shared with them personally stop being. Refused (`409`) when they're the last holder of a
    /// protected role.
    pub async fn remove(tenant_id: uuid::Uuid, user_id: uuid::Uuid, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        Role::ensure_not_last_protected_holder(tenant_id, user_id).await?;

        let now = laravel::now().timestamp();
        db::transaction(async |_| {
            RoleAssignment::query()
                .filter(
                    RoleAssignment::tenant_id.eq(tenant_id)
                        & RoleAssignment::user_id.eq(user_id)
                        & RoleAssignment::deactivated_at.is_null(),
                )
                .update()
                .deactivated_at(Some(now))
                .deactivated_by_user_id(Some(by_user_id))
                .await?;
            PermissionAssignment::query()
                .filter(
                    PermissionAssignment::tenant_id.eq(tenant_id)
                        & PermissionAssignment::user_id.eq(user_id)
                        & PermissionAssignment::deactivated_at.is_null(),
                )
                .update()
                .deactivated_at(Some(now))
                .deactivated_by_user_id(Some(by_user_id))
                .await?;
            GroupMember::query()
                .filter(GroupMember::tenant_id.eq(tenant_id) & GroupMember::user_id.eq(user_id))
                .delete()
                .await?;
            GroupShareGrant::query()
                .filter(GroupShareGrant::tenant_id.eq(tenant_id) & GroupShareGrant::user_id.eq(user_id))
                .delete()
                .await?;
            FolderShare::query()
                .filter(FolderShare::tenant_id.eq(tenant_id) & FolderShare::user_id.eq(user_id))
                .delete()
                .await?;
            TenantUser::query()
                .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.eq(user_id))
                .delete()
                .await?;

            Ok(())
        })
        .await
    }
}

#[factory(TenantUser)]
pub struct TenantUserFactory;

impl TenantUserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<TenantUser> {
        create!(TenantUser {
            tenant_id: fake.uuid(),
            user_id: fake.uuid(),
            role: "member",
        })
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |membership, _| membership.tenant_id(tenant_id))
    }

    pub fn for_user(self, user_id: uuid::Uuid) -> Self {
        self.state(move |membership, _| membership.user_id(user_id))
    }
}
