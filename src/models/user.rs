use laravel::Enum;
use laravel::auth::{Access, Authenticatable, RememberToken, policy};
use laravel::crypt::Encrypted;
use laravel::db::sqlx::types::uuid;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::permission::allow_with;
use crate::models::{
    Document, DocumentWorkflow, DocumentWorkflowComment, DocumentWorkflowParticipant, DocumentWorkflowRecall,
    PermissionAssignment, PermissionName, RoleAssignment, RolePermission, Tenant, TenantPermission, TenantUser,
    UserSignatureDocument,
};
use crate::tenancy::current_tenant_id;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    Customer,
    PlatformAdmin,
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[default]
    pub role: UserRole,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    /// The authenticator app's secret, in base32. Set when setup starts; only counts once
    /// `two_factor_confirmed_at` is set.
    #[serde(skip)]
    pub two_factor_secret: Option<Encrypted<String>>,
    /// When a first code confirmed the authenticator app, turning two-factor sign-in on.
    pub two_factor_confirmed_at: Option<Timestamp>,
    /// SHA-256 hashes of the recovery codes not yet used.
    #[serde(skip)]
    pub two_factor_recovery_codes: Option<Encrypted<Vec<String>>>,
    /// The last authenticator time step accepted, so a code can't be used twice.
    #[serde(skip)]
    pub two_factor_last_step: Option<i64>,
    /// Set while a platform admin has blocked the user from signing in.
    pub disabled_at: Option<Timestamp>,
    pub disabled_by_user_id: Option<uuid::Uuid>,
    /// An IANA timezone they chose to read times in, such as `Europe/London`. `None` follows the
    /// organization's.
    pub timezone: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub memberships: HasMany<TenantUser>,
    #[has_many(foreign_key = "created_by_user_id")]
    pub uploaded_documents: HasMany<Document>,
    #[has_many]
    pub signature_documents: HasMany<UserSignatureDocument>,
    #[has_many(foreign_key = "created_by_user_id")]
    pub created_workflows: HasMany<DocumentWorkflow>,
    #[has_many]
    pub workflow_participations: HasMany<DocumentWorkflowParticipant>,
    #[has_many]
    pub workflow_comments: HasMany<DocumentWorkflowComment>,
    #[has_many(foreign_key = "requested_by_user_id")]
    pub requested_recalls: HasMany<DocumentWorkflowRecall>,
    #[has_many]
    pub role_assignments: HasMany<RoleAssignment>,
    #[has_many]
    pub permission_grants: HasMany<PermissionAssignment>,
}

impl User {
    pub fn is_platform_admin(&self) -> bool {
        self.role == UserRole::PlatformAdmin
    }

    pub fn is_customer(&self) -> bool {
        self.role == UserRole::Customer
    }

    /// Whether signing in asks for a code from their authenticator app.
    pub fn has_two_factor(&self) -> bool {
        self.two_factor_confirmed_at.is_some() && self.two_factor_secret.is_some()
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled_at.is_some()
    }

    /// The timezone they read times in: their own choice, else the organization's they're in,
    /// else UTC.
    pub fn reads_times_in(&self, tenant: Option<&Tenant>) -> String {
        self.timezone
            .clone()
            .or_else(|| tenant.map(|tenant| tenant.timezone.clone()))
            .unwrap_or_else(|| "UTC".to_string())
    }

    /// Whether an organization's admins may change the user's name, email and password: only
    /// when the user belongs to that organization alone, as the account is shared otherwise.
    /// Platform admins are only managed on the platform.
    pub async fn is_managed_by(&self, tenant_id: uuid::Uuid) -> laravel::Result<bool> {
        if self.is_platform_admin() {
            return Ok(false);
        }

        let tenant_ids = TenantUser::query()
            .filter(TenantUser::user_id.eq(self.id))
            .pluck(TenantUser::tenant_id)
            .await?;

        Ok(tenant_ids == [tenant_id])
    }

    /// Why the user may not impersonate `target` in the tenant, or `None` when they may. Beyond
    /// `users.impersonate`, impersonating must never gain the user anything: platform admins
    /// can only be impersonated by platform admins, and nobody can impersonate someone holding a
    /// permission they don't hold themselves.
    pub async fn impersonation_refusal(
        &self,
        target: &User,
        tenant_id: uuid::Uuid,
    ) -> laravel::Result<Option<&'static str>> {
        if target.id == self.id {
            return Ok(Some("This is you"));
        }
        if !self.has_permission(tenant_id, PermissionName::ImpersonateUsers).await? {
            return Ok(Some("You aren't allowed to impersonate users."));
        }
        if self.is_platform_admin() {
            return Ok(None);
        }
        if target.is_platform_admin() {
            return Ok(Some("Platform admins can't be impersonated."));
        }

        let own = self.held_permissions(tenant_id).await?;
        let gains_permissions = target
            .held_permissions(tenant_id)
            .await?
            .iter()
            .any(|permission| !own.contains(permission));

        Ok(gains_permissions.then_some("They hold permissions you don't, so you can't impersonate them."))
    }

    /// Whether the user holds `permission` in the tenant, directly or through a role.
    pub async fn has_permission(&self, tenant_id: uuid::Uuid, permission: PermissionName) -> laravel::Result<bool> {
        Ok(self.held_permissions(tenant_id).await?.contains(&permission))
    }

    /// Every permission the user holds in the tenant, directly or through a role. Platform
    /// admins hold every permission everywhere, so what an organization is allowed can't lock
    /// them out of it.
    pub async fn held_permissions(&self, tenant_id: uuid::Uuid) -> laravel::Result<Vec<PermissionName>> {
        if self.is_platform_admin() {
            return Ok(PermissionName::ALL.to_vec());
        }

        let grants = self.active_grants(tenant_id).await?;

        Ok(PermissionName::ALL
            .into_iter()
            .filter(|name| grants.iter().any(|grant| grant.permission == *name))
            .collect())
    }

    /// The grants that give the user permissions in the tenant right now, directly or through a
    /// role. Only grants, assignments and roles that are neither deactivated, deleted nor expired
    /// count, and only for permissions the tenant is allowed.
    pub async fn active_grants(&self, tenant_id: uuid::Uuid) -> laravel::Result<Vec<ActiveGrant>> {
        let now = laravel::now();

        let mut grants: Vec<ActiveGrant> = PermissionAssignment::query()
            .filter(
                PermissionAssignment::tenant_id.eq(tenant_id)
                    & PermissionAssignment::user_id.eq(self.id)
                    & PermissionAssignment::deactivated_at.is_null()
                    & PermissionAssignment::deleted_at.is_null()
                    & (PermissionAssignment::expires_at.is_null() | PermissionAssignment::expires_at.gt(now.clone())),
            )
            .with(PermissionAssignment::permission)
            .get()
            .await?
            .into_iter()
            .map(|grant| ActiveGrant {
                permission: grant.permission.name,
                role: None,
                expires_at: grant.expires_at,
            })
            .collect();

        let assignments: Vec<RoleAssignment> = RoleAssignment::query()
            .filter(
                RoleAssignment::tenant_id.eq(tenant_id)
                    & RoleAssignment::user_id.eq(self.id)
                    & RoleAssignment::deactivated_at.is_null()
                    & RoleAssignment::deleted_at.is_null()
                    & (RoleAssignment::expires_at.is_null() | RoleAssignment::expires_at.gt(now)),
            )
            .with(RoleAssignment::role)
            .get()
            .await?
            .into_iter()
            .filter(|assignment| {
                assignment.role.tenant_id == tenant_id
                    && assignment.role.deactivated_at.is_none()
                    && assignment.role.deleted_at.is_none()
            })
            .collect();

        if !assignments.is_empty() {
            let role_ids: Vec<uuid::Uuid> = assignments.iter().map(|assignment| assignment.role_id).collect();
            let role_grants = RolePermission::query()
                .filter(
                    RolePermission::role_id.is_in(&role_ids)
                        & RolePermission::deactivated_at.is_null()
                        & RolePermission::deleted_at.is_null(),
                )
                .with(RolePermission::permission)
                .get()
                .await?;

            for assignment in &assignments {
                grants.extend(
                    role_grants
                        .iter()
                        .filter(|grant| grant.role_id == assignment.role_id)
                        .map(|grant| ActiveGrant {
                            permission: grant.permission.name,
                            role: Some(assignment.role.name.clone()),
                            expires_at: assignment.expires_at,
                        }),
                );
            }
        }

        if grants.is_empty() {
            return Ok(grants);
        }

        let allowed = TenantPermission::allowed(tenant_id).await?;
        grants.retain(|grant| allowed.contains(&grant.permission));

        Ok(grants)
    }
}

/// A permission the user holds right now, and where it comes from.
#[derive(Clone, Debug)]
pub struct ActiveGrant {
    pub permission: PermissionName,
    /// The role that grants it, or `None` for a direct grant.
    pub role: Option<String>,
    /// When the direct grant or role assignment lapses.
    pub expires_at: Option<Timestamp>,
}

/// Who may see and act on the organization's users. Permission-based, in the tenant being viewed,
/// except that only platform admins delete access.
pub struct UserPolicy;

#[policy]
impl UserPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allow_with(user, PermissionName::ViewUsers, "You aren't allowed to view users.").await
    }

    /// Adding people to the organization, editing their details, sending them password resets
    /// and removing them.
    pub async fn manage(user: &User) -> laravel::Result<Access> {
        allow_with(user, PermissionName::ManageUsers, "You aren't allowed to manage users.").await
    }

    pub async fn impersonate(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ImpersonateUsers,
            "You aren't allowed to impersonate users.",
        )
        .await
    }

    /// Changing a member's name, email or password in the current tenant: needs `users.manage`,
    /// and only for accounts that belong to this organization alone, since the account is shared
    /// otherwise.
    pub async fn update_member(user: &User, member: &User) -> laravel::Result<Access> {
        let Some(tenant_id) = current_tenant_id() else {
            return Ok(Access::deny("You aren't allowed to manage users."));
        };
        if !user.has_permission(tenant_id, PermissionName::ManageUsers).await? {
            return Ok(Access::deny("You aren't allowed to manage users."));
        }

        Ok(if member.is_managed_by(tenant_id).await? {
            Access::allow()
        } else {
            Access::deny("Their account is shared with other organizations, so only platform admins can change it.")
        })
    }

    /// Impersonating one particular member of the current tenant. See
    /// [`User::impersonation_refusal`].
    pub async fn impersonate_member(user: &User, target: &User) -> laravel::Result<Access> {
        let Some(tenant_id) = current_tenant_id() else {
            return Ok(Access::deny("You aren't allowed to impersonate users."));
        };

        Ok(match user.impersonation_refusal(target, tenant_id).await? {
            None => Access::allow(),
            Some(reason) => Access::deny(reason),
        })
    }

    /// Assigning roles and granting permissions, changing their expiry, and deactivating them.
    pub async fn manage_access(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ManageAccess,
            "You aren't allowed to manage users' access.",
        )
        .await
    }

    pub fn delete_access(user: &User) -> Access {
        if user.is_platform_admin() {
            Access::allow()
        } else {
            Access::deny("Only platform admins can delete access; deactivate it instead.")
        }
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            role: UserRole::Customer,
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
            two_factor_secret: crate::two_factor::new_secret(),
            two_factor_confirmed_at: laravel::now(),
        })
    }

    /// Someone who hasn't set up two-factor sign-in. Everyone else is made with it on, as anyone
    /// with privileges must have it.
    pub fn without_two_factor(self) -> Self {
        self.state(|user, _| {
            user.two_factor_secret(None::<String>)
                .two_factor_confirmed_at(None::<Timestamp>)
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn disabled(self) -> Self {
        self.state(|user, _| user.disabled_at(Some(laravel::now().timestamp())))
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.role(UserRole::PlatformAdmin))
    }
}
