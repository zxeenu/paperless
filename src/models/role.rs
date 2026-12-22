use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::permission::allow_with;
use crate::models::{
    Permission, PermissionName, RoleAssignment, RolePermission, Tenant, TenantPermission, TenantUser, User, UserRole,
};
use laravel::auth::{Access, policy};

/// A named set of permissions within a tenant, assigned to users through [`RoleAssignment`].
///
/// Tenant admins deactivate roles; only platform admins delete them.
#[tenant_owned]
#[model]
pub struct Role {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,

    pub name: String,
    pub description: Option<String>,

    /// Can't be renamed, changed, deactivated or deleted, and always keeps at least one holder
    /// in the organization, so nobody gets locked out. Each organization's Admin role is.
    #[default]
    pub protected: bool,

    pub deactivated_at: Option<Timestamp>,
    pub deactivated_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[has_many]
    pub permissions: HasMany<RolePermission>,
    #[has_many]
    pub assignments: HasMany<RoleAssignment>,
}

impl Role {
    pub const ADMIN: &str = "Admin";

    /// Deleted roles are treated as if they didn't exist.
    pub fn ensure_exists(&self) -> laravel::Result<()> {
        laravel::abort_if(self.deleted_at.is_some(), StatusCode::NOT_FOUND)
    }

    pub async fn soft_delete(&mut self, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        self.update()
            .deleted_at(Some(laravel::now().timestamp()))
            .deleted_by_user_id(Some(by_user_id))
            .await?;

        Ok(())
    }

    /// Protects the role, or lifts its protection. Deleted roles are `404`, and deactivated
    /// ones can't be protected (`409`), since nobody could be kept holding them.
    pub async fn set_protected(&mut self, protected: bool) -> laravel::Result<()> {
        self.ensure_exists()?;
        if protected && self.deactivated_at.is_some() {
            laravel::abort!(
                StatusCode::CONFLICT,
                crate::tr!("users.theRoleIsDeactivated", name = self.name)
            );
        }

        self.update().protected(protected).await?;

        Ok(())
    }

    /// Refuses with `409` when the role is protected.
    pub fn ensure_unprotected(&self) -> laravel::Result<()> {
        if self.protected {
            laravel::abort!(
                StatusCode::CONFLICT,
                crate::tr!("users.theRoleIsProtected", name = self.name)
            );
        }

        Ok(())
    }

    /// Refuses with `409` when taking this protected role from `user_id` would leave nobody in
    /// the organization holding it. Platform admins don't count: they aren't the organization's.
    pub async fn ensure_held_without(&self, user_id: uuid::Uuid) -> laravel::Result<()> {
        if !self.protected {
            return Ok(());
        }

        let holder_ids = RoleAssignment::scoped(self.tenant_id)
            .filter(
                RoleAssignment::role_id.eq(self.id)
                    & RoleAssignment::user_id.ne(user_id)
                    & RoleAssignment::deactivated_at.is_null()
                    & RoleAssignment::deleted_at.is_null()
                    & (RoleAssignment::expires_at.is_null() | RoleAssignment::expires_at.gt(laravel::now())),
            )
            .pluck(RoleAssignment::user_id)
            .await?;
        let member_ids = TenantUser::query()
            .filter(TenantUser::tenant_id.eq(self.tenant_id) & TenantUser::user_id.is_in(&holder_ids))
            .pluck(TenantUser::user_id)
            .await?;
        let still_held = User::query()
            .filter(User::id.is_in(&member_ids) & User::role.ne(UserRole::PlatformAdmin))
            .exists()
            .await?;

        if !still_held {
            laravel::abort!(
                StatusCode::CONFLICT,
                crate::tr!("users.theyreTheLastPerson", name = self.name)
            );
        }

        Ok(())
    }

    /// Refuses with `409` when the user is the last holder of any protected role in the tenant,
    /// such as before they leave the organization.
    pub async fn ensure_not_last_protected_holder(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<()> {
        let held_role_ids = RoleAssignment::scoped(tenant_id)
            .filter(
                RoleAssignment::user_id.eq(user_id)
                    & RoleAssignment::deactivated_at.is_null()
                    & RoleAssignment::deleted_at.is_null(),
            )
            .pluck(RoleAssignment::role_id)
            .await?;

        for role in Role::scoped(tenant_id)
            .filter(Role::id.is_in(&held_role_ids) & Role::protected.eq(true) & Role::deleted_at.is_null())
            .get()
            .await?
        {
            role.ensure_held_without(user_id).await?;
        }

        Ok(())
    }

    /// The permissions the role grants, counting only grants that are active.
    pub async fn granted_permissions(&self) -> laravel::Result<Vec<PermissionName>> {
        let permission_ids = RolePermission::scoped(self.tenant_id)
            .filter(
                RolePermission::role_id.eq(self.id)
                    & RolePermission::deactivated_at.is_null()
                    & RolePermission::deleted_at.is_null(),
            )
            .pluck(RolePermission::permission_id)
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

    /// Makes the role grant exactly `names`: missing grants are added, deactivated ones that are
    /// wanted again are reactivated, and unwanted ones are deactivated by `by_user_id`.
    pub async fn sync_permissions(
        &self,
        names: &[PermissionName],
        by_user_id: impl Into<Option<uuid::Uuid>>,
    ) -> laravel::Result<()> {
        let by_user_id = by_user_id.into();
        let wanted = Permission::query()
            .filter(Permission::name.is_in(names.iter().copied()))
            .get()
            .await?;
        let grants = RolePermission::scoped(self.tenant_id)
            .filter(RolePermission::role_id.eq(self.id) & RolePermission::deleted_at.is_null())
            .get()
            .await?;

        for mut grant in grants.iter().cloned() {
            let is_wanted = wanted.iter().any(|permission| permission.id == grant.permission_id);

            match (is_wanted, grant.deactivated_at.is_some()) {
                (true, true) => {
                    grant
                        .update()
                        .deactivated_at(None::<Timestamp>)
                        .deactivated_by_user_id(None::<uuid::Uuid>)
                        .await?;
                }
                (false, false) => {
                    grant
                        .update()
                        .deactivated_at(Some(laravel::now().timestamp()))
                        .deactivated_by_user_id(by_user_id)
                        .await?;
                }
                _ => {}
            }
        }

        for permission in wanted {
            if !grants.iter().any(|grant| grant.permission_id == permission.id) {
                create!(RolePermission {
                    tenant_id: self.tenant_id,
                    role_id: self.id,
                    permission_id: permission.id,
                })
                .await?;
            }
        }

        Ok(())
    }

    /// The tenant's Admin role, if it has one.
    pub async fn admin(tenant_id: uuid::Uuid) -> laravel::Result<Option<Role>> {
        Role::scoped(tenant_id)
            .filter(Role::name.eq(Role::ADMIN) & Role::deleted_at.is_null())
            .first()
            .await
    }

    /// Makes the Admin role grant exactly the permissions the organization is allowed. Runs
    /// whenever those change, so the Admin role always grants everything the organization has.
    pub async fn sync_admin(tenant_id: uuid::Uuid, by_user_id: Option<uuid::Uuid>) -> laravel::Result<()> {
        if let Some(admin) = Role::admin(tenant_id).await? {
            admin
                .sync_permissions(&TenantPermission::allowed(tenant_id).await?, by_user_id)
                .await?;
        }

        Ok(())
    }

    /// Makes sure the tenant has a protected Admin role, granting exactly the permissions the
    /// organization is allowed.
    pub async fn ensure_admin(tenant_id: uuid::Uuid) -> laravel::Result<Role> {
        let role = match Role::admin(tenant_id).await? {
            Some(role) => role,
            None => {
                create!(Role {
                    tenant_id: tenant_id,
                    name: Role::ADMIN,
                    description: Some("Every permission the organization is allowed."),
                    protected: true,
                })
                .await?
            }
        };

        Role::sync_admin(tenant_id, None).await?;

        Ok(role)
    }

    /// Makes the user hold the role with no expiry, switching their assignment back on if it was
    /// deactivated, as when they were removed from the organization.
    pub async fn give(&self, user_id: uuid::Uuid) -> laravel::Result<()> {
        RoleAssignment::scoped(self.tenant_id)
            .filter(
                RoleAssignment::role_id.eq(self.id)
                    & RoleAssignment::user_id.eq(user_id)
                    & RoleAssignment::deleted_at.is_null(),
            )
            .update()
            .deactivated_at(None::<Timestamp>)
            .deactivated_by_user_id(None::<uuid::Uuid>)
            .expires_at(None::<Timestamp>)
            .await?;

        self.ensure_assigned(user_id).await
    }

    /// Assigns the role to the user, unless they already hold it. A deactivated or expired
    /// assignment counts as held, so an admin's decision to revoke it stands.
    pub async fn ensure_assigned(&self, user_id: uuid::Uuid) -> laravel::Result<()> {
        let assigned = RoleAssignment::scoped(self.tenant_id)
            .filter(
                RoleAssignment::role_id.eq(self.id)
                    & RoleAssignment::user_id.eq(user_id)
                    & RoleAssignment::deleted_at.is_null(),
            )
            .exists()
            .await?;

        if !assigned {
            create!(RoleAssignment {
                tenant_id: self.tenant_id,
                role_id: self.id,
                user_id: user_id,
            })
            .await?;
        }

        Ok(())
    }
}

/// Who may manage the tenant's roles. Permission-based, except that only platform admins delete.
pub struct RolePolicy;

#[policy]
impl RolePolicy {
    /// Creating roles, changing them and the permissions they grant, and deactivating them.
    pub async fn manage(user: &User) -> laravel::Result<Access> {
        allow_with(user, PermissionName::ManageRoles, "users.notAllowedToManageRoles").await
    }

    pub fn delete(user: &User) -> Access {
        if user.is_platform_admin() {
            Access::allow()
        } else {
            Access::deny(crate::tr!("users.onlyPlatformAdminsDeleteRoles"))
        }
    }

    /// Protecting a role from the organization, or lifting its protection.
    pub fn protect(user: &User) -> Access {
        if user.is_platform_admin() {
            Access::allow()
        } else {
            Access::deny(crate::tr!("users.onlyPlatformAdminsProtectRoles"))
        }
    }
}

#[factory(Role)]
pub struct RoleFactory;

impl RoleFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Role> {
        create!(Role {
            tenant: Tenant::factory(),
            name: "Department head",
        })
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |role, _| role.tenant_id(tenant_id))
    }
}
