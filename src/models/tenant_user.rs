use laravel::db::{self, Condition, sqlx::types::uuid};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{
    FolderShare, GroupMember, GroupShareGrant, PermissionAssignment, RecallApprovalMember, Role, RoleAssignment,
    Tenant, TenantUserRemoval, User, UserLog,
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
    /// Matches the user's membership of the tenant.
    pub fn membership(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> Condition {
        TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.eq(user_id)
    }

    pub async fn is_member(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<bool> {
        TenantUser::query()
            .filter(TenantUser::membership(tenant_id, user_id))
            .exists()
            .await
    }

    /// Adds the user to the tenant with `role` unless they're already a member. Returns whether
    /// they were added.
    pub async fn ensure(tenant_id: uuid::Uuid, user_id: uuid::Uuid, role: &str) -> laravel::Result<bool> {
        if TenantUser::is_member(tenant_id, user_id).await? {
            return Ok(false);
        }
        create!(TenantUser {
            tenant_id: tenant_id,
            user_id: user_id,
            role: role,
        })
        .await?;

        Ok(true)
    }

    /// Which of `user_ids` are the tenant's members.
    pub async fn members_among(tenant_id: uuid::Uuid, user_ids: &[uuid::Uuid]) -> laravel::Result<Vec<uuid::Uuid>> {
        TenantUser::query()
            .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.is_in(user_ids))
            .pluck(TenantUser::user_id)
            .await
    }

    /// Removes the user from the organization, recording it as a `TenantUserRemoval`. Their roles
    /// and direct grants there are deactivated by `by_user_id`, not deleted: reactivating them
    /// switches those back on, while inviting them again by email brings them back switched off.
    /// They leave its groups and its list of members whose recalls need approval, lose their
    /// grants to share with them, and folders shared with them personally stop being. Refused
    /// (`409`) when they're the last holder of a protected role. Their live connections are
    /// closed, so they stop hearing its changes.
    pub async fn remove(tenant_id: uuid::Uuid, user_id: uuid::Uuid, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        Role::ensure_not_last_protected_holder(tenant_id, user_id).await?;

        let now = laravel::now().timestamp();
        let role = TenantUser::query()
            .filter(TenantUser::membership(tenant_id, user_id))
            .pluck(TenantUser::role)
            .await?
            .pop()
            .unwrap_or_else(|| "customer".to_string());
        db::transaction(async |_| {
            RoleAssignment::scoped(tenant_id)
                .filter(RoleAssignment::user_id.eq(user_id) & RoleAssignment::deactivated_at.is_null())
                .update()
                .deactivated_at(Some(now))
                .deactivated_by_user_id(Some(by_user_id))
                .await?;
            PermissionAssignment::scoped(tenant_id)
                .filter(PermissionAssignment::user_id.eq(user_id) & PermissionAssignment::deactivated_at.is_null())
                .update()
                .deactivated_at(Some(now))
                .deactivated_by_user_id(Some(by_user_id))
                .await?;
            GroupMember::scoped(tenant_id)
                .filter(GroupMember::user_id.eq(user_id))
                .delete()
                .await?;
            GroupShareGrant::scoped(tenant_id)
                .filter(GroupShareGrant::user_id.eq(user_id))
                .delete()
                .await?;
            FolderShare::scoped(tenant_id)
                .filter(FolderShare::user_id.eq(user_id))
                .delete()
                .await?;
            RecallApprovalMember::scoped(tenant_id)
                .filter(RecallApprovalMember::user_id.eq(user_id))
                .delete()
                .await?;
            TenantUser::query()
                .filter(TenantUser::membership(tenant_id, user_id))
                .delete()
                .await?;
            create!(TenantUserRemoval {
                tenant_id: tenant_id,
                user_id: user_id,
                role: role.clone(),
                removed_at: now,
                removed_by_user_id: Some(by_user_id),
            })
            .await?;
            UserLog::record(user_id, Some(tenant_id), Some(by_user_id), "membership.removed", None).await?;

            Ok(())
        })
        .await?;
        crate::live_updates::disconnect(user_id).await;

        Ok(())
    }

    /// Lets a former member back in with the role they had, switching their roles and direct
    /// grants here back on as the removal left them, once they accept the invitation `by_user_id`
    /// sent. Groups, share grants and folder shares were
    /// deleted by the removal and don't come back.
    pub async fn reactivate(removal: &TenantUserRemoval, by_user_id: Option<uuid::Uuid>) -> laravel::Result<()> {
        db::transaction(async |_| {
            create!(TenantUser {
                tenant_id: removal.tenant_id,
                user_id: removal.user_id,
                role: removal.role.clone(),
            })
            .await?;
            let roles = removal.roles_taken().count().await?;
            let grants = removal.grants_taken().count().await?;
            UserLog::record(
                removal.user_id,
                Some(removal.tenant_id),
                by_user_id,
                "membership.reactivated",
                Some(serde_json::json!({ "restored": format!("{roles} role(s), {grants} direct permission(s)") })),
            )
            .await?;
            removal
                .roles_taken()
                .update()
                .deactivated_at(None::<Timestamp>)
                .deactivated_by_user_id(None::<uuid::Uuid>)
                .await?;
            removal
                .grants_taken()
                .update()
                .deactivated_at(None::<Timestamp>)
                .deactivated_by_user_id(None::<uuid::Uuid>)
                .await?;
            TenantUserRemoval::scoped(removal.tenant_id)
                .filter(TenantUserRemoval::id.eq(removal.id))
                .update()
                .reactivated_at(Some(laravel::now().timestamp()))
                .reactivated_by_user_id(by_user_id)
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
            role: "customer",
        })
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |membership, _| membership.tenant_id(tenant_id))
    }

    pub fn for_user(self, user_id: uuid::Uuid) -> Self {
        self.state(move |membership, _| membership.user_id(user_id))
    }
}
