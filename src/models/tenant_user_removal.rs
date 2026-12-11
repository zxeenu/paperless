use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::{PermissionAssignment, RoleAssignment, Tenant, TenantUser, User};

/// Someone removed from an organization, and whether they were let back in. Their roles and
/// direct grants there were deactivated at exactly `removed_at`, which is how reactivating finds
/// the ones to switch back on.
#[tenant_owned]
#[model]
pub struct TenantUserRemoval {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    /// Their `tenant_users.role`, given back if they're reactivated.
    pub role: String,

    pub removed_at: Timestamp,
    pub removed_by_user_id: Option<uuid::Uuid>,

    pub reactivated_at: Option<Timestamp>,
    pub reactivated_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub removed_by_user: BelongsTo<Option<User>>,
}

impl TenantUserRemoval {
    /// Each former member's latest removal, for people who aren't members again.
    pub async fn former_members(tenant_id: uuid::Uuid) -> laravel::Result<Vec<Self>> {
        let member_ids = TenantUser::query()
            .filter(TenantUser::tenant_id.eq(tenant_id))
            .pluck(TenantUser::user_id)
            .await?;
        let removals = Self::query()
            .filter(
                Self::tenant_id.eq(tenant_id) & Self::reactivated_at.is_null() & Self::user_id.is_not_in(&member_ids),
            )
            .order_by(Self::removed_at.desc())
            .with((Self::user, Self::removed_by_user))
            .get()
            .await?;

        let mut seen = Vec::new();
        Ok(removals
            .into_iter()
            .filter(|removal| {
                let first = !seen.contains(&removal.user_id);
                seen.push(removal.user_id);
                first
            })
            .collect())
    }

    /// The latest removal of a former member, while they aren't a member again.
    pub async fn latest(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<Option<Self>> {
        if TenantUser::is_member(tenant_id, user_id).await? {
            return Ok(None);
        }

        Self::query()
            .filter(Self::tenant_id.eq(tenant_id) & Self::user_id.eq(user_id) & Self::reactivated_at.is_null())
            .order_by(Self::removed_at.desc())
            .first()
            .await
    }

    /// The role assignments this removal deactivated, which reactivating switches back on.
    pub fn roles_taken(&self) -> laravel::db::Builder<RoleAssignment> {
        RoleAssignment::query().filter(
            RoleAssignment::tenant_id.eq(self.tenant_id)
                & RoleAssignment::user_id.eq(self.user_id)
                & RoleAssignment::deactivated_at.eq(self.removed_at)
                & RoleAssignment::deleted_at.is_null(),
        )
    }

    /// The direct grants this removal deactivated, which reactivating switches back on.
    pub fn grants_taken(&self) -> laravel::db::Builder<PermissionAssignment> {
        PermissionAssignment::query().filter(
            PermissionAssignment::tenant_id.eq(self.tenant_id)
                & PermissionAssignment::user_id.eq(self.user_id)
                & PermissionAssignment::deactivated_at.eq(self.removed_at)
                & PermissionAssignment::deleted_at.is_null(),
        )
    }
}

#[factory(TenantUserRemoval)]
pub struct TenantUserRemovalFactory;

impl TenantUserRemovalFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<TenantUserRemoval> {
        create!(TenantUserRemoval {
            tenant: Tenant::factory(),
            user: User::factory(),
            role: "member",
            removed_at: laravel::now(),
        })
    }
}
