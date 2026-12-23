use laravel::Enum;
use laravel::auth::{Access, Authenticatable, RememberToken, policy};
use laravel::crypt::Encrypted;
use laravel::db::Condition;
use laravel::db::sqlx::types::uuid;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::permission::{allow_with, platform_admin_only};
use crate::models::{
    Document, DocumentWorkflow, DocumentWorkflowComment, DocumentWorkflowParticipant, DocumentWorkflowRecall,
    Permission, PermissionAssignment, PermissionName, Role, RoleAssignment, RolePermission, Tenant, TenantPermission,
    TenantUser, UserSignatureDocument,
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

/// Set for the length of a request that only reads (see `remember_permissions`): nothing in it
/// changes grants, so each person's permissions are looked up once and remembered. Requests that
/// write, commands and jobs always look again, as they may have just changed them.
pub const READ_ONLY_REQUEST: &str = "permissions.read_only_request";

fn held_from(grants: Vec<ActiveGrant>) -> laravel::Result<Vec<PermissionName>> {
    Ok(PermissionName::ALL
        .into_iter()
        .filter(|name| grants.iter().any(|grant| grant.permission == *name))
        .collect())
}

impl User {
    pub fn is_platform_admin(&self) -> bool {
        self.role == UserRole::PlatformAdmin
    }

    /// Whether signing in asks for a code from their authenticator app.
    pub fn has_two_factor(&self) -> bool {
        self.two_factor_confirmed_at.is_some() && self.two_factor_secret.is_some()
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled_at.is_some()
    }

    /// Matches the tenant's members.
    pub fn member_of(tenant_id: uuid::Uuid) -> Condition {
        let members = TenantUser::query()
            .filter(TenantUser::tenant_id.eq(tenant_id))
            .select_column(TenantUser::user_id);

        User::id.is_in(members)
    }

    /// The tenant's members, by name.
    pub async fn members_of(tenant_id: uuid::Uuid) -> laravel::Result<Vec<User>> {
        User::query()
            .filter(User::member_of(tenant_id))
            .order_by(User::name.asc())
            .get()
            .await
    }

    /// The tenant's members who hold `permission` there, as `has_permission` decides it for each,
    /// by name: platform admins, and anyone with a live grant of it, directly or through a live
    /// role, while the tenant is allowed it.
    pub async fn holding(tenant_id: uuid::Uuid, permission: PermissionName) -> laravel::Result<Vec<User>> {
        let members = User::query()
            .filter(User::member_of(tenant_id))
            .order_by(User::name.asc());
        let platform_admins = User::role.eq(UserRole::PlatformAdmin);
        if !TenantPermission::allowed(tenant_id).await?.contains(&permission) {
            return members.filter(platform_admins).get().await;
        }

        let now = laravel::now();
        let permission_id = || {
            Permission::query()
                .filter(Permission::name.eq(permission))
                .select_column(Permission::id)
        };
        let direct = PermissionAssignment::scoped(tenant_id)
            .filter(
                PermissionAssignment::permission_id.is_in(permission_id())
                    & PermissionAssignment::deactivated_at.is_null()
                    & PermissionAssignment::deleted_at.is_null()
                    & (PermissionAssignment::expires_at.is_null() | PermissionAssignment::expires_at.gt(now.clone())),
            )
            .select_column(PermissionAssignment::user_id);
        let live_roles = Role::scoped(tenant_id)
            .filter(Role::deactivated_at.is_null() & Role::deleted_at.is_null())
            .select_column(Role::id);
        let granting_roles = RolePermission::scoped(tenant_id)
            .filter(
                RolePermission::permission_id.is_in(permission_id())
                    & RolePermission::role_id.is_in(live_roles)
                    & RolePermission::deactivated_at.is_null()
                    & RolePermission::deleted_at.is_null(),
            )
            .select_column(RolePermission::role_id);
        let through_roles = RoleAssignment::scoped(tenant_id)
            .filter(
                RoleAssignment::role_id.is_in(granting_roles)
                    & RoleAssignment::deactivated_at.is_null()
                    & RoleAssignment::deleted_at.is_null()
                    & (RoleAssignment::expires_at.is_null() | RoleAssignment::expires_at.gt(now)),
            )
            .select_column(RoleAssignment::user_id);

        members
            .filter(platform_admins | User::id.is_in(direct) | User::id.is_in(through_roles))
            .get()
            .await
    }

    /// The timezone they read times in: their own choice, else the organization's they're in,
    /// else UTC.
    pub fn reads_times_in(&self, tenant: Option<&Tenant>) -> String {
        self.timezone
            .clone()
            .or_else(|| tenant.map(|tenant| tenant.timezone.clone()))
            .unwrap_or_else(|| "UTC".to_string())
    }

    /// Why the user may not impersonate `target` in the tenant, or `None` when they may. Beyond
    /// `users.impersonate`, impersonating must never gain the user anything: platform admins
    /// can only be impersonated by platform admins, and nobody can impersonate someone holding a
    /// permission they don't hold themselves.
    pub async fn impersonation_refusal(&self, target: &User, tenant_id: uuid::Uuid) -> laravel::Result<Option<String>> {
        if target.id == self.id {
            return Ok(Some(crate::tr!("users.thisIsYou")));
        }
        let own = self.held_permissions(tenant_id).await?;
        if !own.contains(&PermissionName::ImpersonateUsers) {
            return Ok(Some(crate::tr!("users.notAllowedToImpersonate")));
        }
        if self.is_platform_admin() {
            return Ok(None);
        }
        if target.is_platform_admin() {
            return Ok(Some(crate::tr!("users.platformAdminsCantBeImpersonated")));
        }

        let gains_permissions = target
            .held_permissions(tenant_id)
            .await?
            .iter()
            .any(|permission| !own.contains(permission));

        Ok(gains_permissions.then(|| crate::tr!("users.theyHoldPermissionsYouDont")))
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

        if laravel::context::get_hidden::<bool>(READ_ONLY_REQUEST).unwrap_or(false) {
            laravel::once_for((self.id, tenant_id), async |(user_id, tenant_id)| {
                held_from(User::grants_of(user_id, tenant_id).await?)
            })
            .await
        } else {
            held_from(User::grants_of(self.id, tenant_id).await?)
        }
    }

    /// The grants that give the user permissions in the tenant right now, directly or through a
    /// role. Only grants, assignments and roles that are neither deactivated, deleted nor expired
    /// count, and only for permissions the tenant is allowed.
    pub async fn active_grants(&self, tenant_id: uuid::Uuid) -> laravel::Result<Vec<ActiveGrant>> {
        User::grants_of(self.id, tenant_id).await
    }

    async fn grants_of(user_id: uuid::Uuid, tenant_id: uuid::Uuid) -> laravel::Result<Vec<ActiveGrant>> {
        let now = laravel::now();

        let mut grants: Vec<ActiveGrant> = PermissionAssignment::scoped(tenant_id)
            .filter(
                PermissionAssignment::user_id.eq(user_id)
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

        let assignments: Vec<RoleAssignment> = RoleAssignment::scoped(tenant_id)
            .filter(
                RoleAssignment::user_id.eq(user_id)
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
            let role_grants = RolePermission::scoped(tenant_id)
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
        allow_with(user, PermissionName::ViewUsers, "users.notAllowedToViewUsers").await
    }

    /// Adding people to the organization and removing them. Their account is their own: nobody in
    /// the organization changes their name, email, password or two-factor sign-in.
    pub async fn manage(user: &User) -> laravel::Result<Access> {
        allow_with(user, PermissionName::ManageUsers, "users.notAllowedToManageUsers").await
    }

    pub async fn impersonate(user: &User) -> laravel::Result<Access> {
        allow_with(user, PermissionName::ImpersonateUsers, "users.notAllowedToImpersonate").await
    }

    /// Impersonating one particular member of the current tenant. See
    /// [`User::impersonation_refusal`].
    pub async fn impersonate_member(user: &User, target: &User) -> laravel::Result<Access> {
        let Some(tenant_id) = current_tenant_id() else {
            return Ok(Access::deny(crate::tr!("users.notAllowedToImpersonate")));
        };

        Ok(match user.impersonation_refusal(target, tenant_id).await? {
            None => Access::allow(),
            Some(reason) => Access::deny(reason),
        })
    }

    /// Assigning roles and granting permissions, changing their expiry, and deactivating them.
    pub async fn manage_access(user: &User) -> laravel::Result<Access> {
        allow_with(user, PermissionName::ManageAccess, "users.notAllowedToManageAccess").await
    }

    /// Putting other members in someone's place in running workflows they still have to sign,
    /// as when removing them from the organization.
    pub async fn replace_signatories(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ChangeOngoingSignatories,
            "workflows.notAllowedToChangeSignatories",
        )
        .await
    }

    pub fn delete_access(user: &User) -> Access {
        platform_admin_only(user, "users.onlyPlatformAdminsDeleteAccess")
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

    pub fn named(self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.state(move |user, _| user.name(name.clone()))
    }

    /// Someone who belongs to the organization, as a customer; chain it to join several.
    pub fn member_of(self, tenant_id: uuid::Uuid) -> Self {
        self.has(User::memberships, TenantUser::factory().for_tenant(tenant_id))
    }
}
