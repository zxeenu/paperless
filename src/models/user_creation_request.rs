use laravel::Enum;
use laravel::db::{self, sqlx::types::uuid};
use laravel::hash::{self, Password, PasswordHash};
use laravel::http::StatusCode;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, ToSpan};
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::{Role, Tenant, TenantUser, TenantUserRemoval, User, UserLog, UserRole};

/// How long an invitation link works.
const INVITATION_DAYS: i64 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CreationRequestStatus {
    Pending,
    Accepted,
    Revoked,
}

/// What accepting an invitation gives besides membership.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InvitedAccess {
    /// Nothing: roles are given once they've joined.
    Member,
    /// The organization's protected Admin role. Only the platform invites admins.
    Admin,
    /// What a former member had when they were removed.
    Former,
}

/// An invitation to join an organization, whether or not the email address has an account. The
/// membership is only made when the person accepts, and with it the account they need, with the
/// name they give themselves.
#[tenant_owned]
#[model]
pub struct UserCreationRequest {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub email: String,
    pub invited_by_user_id: Option<uuid::Uuid>,
    #[default]
    pub access: InvitedAccess,
    /// SHA-256 of the emailed token, which is never stored.
    pub token_hash: String,
    pub expires_at: Timestamp,
    #[default]
    pub status: CreationRequestStatus,

    pub accepted_at: Option<Timestamp>,
    pub accepted_user_id: Option<uuid::Uuid>,
    pub revoked_at: Option<Timestamp>,
    pub revoked_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub invited_by_user: BelongsTo<Option<User>>,
}

impl UserCreationRequest {
    /// Invites `email` to the organization on behalf of `by_user_id`. Returns the invitation and
    /// the token for its link.
    pub async fn invite(
        tenant_id: uuid::Uuid,
        email: &str,
        by_user_id: uuid::Uuid,
        access: InvitedAccess,
    ) -> laravel::Result<(Self, String)> {
        let token = new_token();
        let invitation = create!(UserCreationRequest {
            tenant_id: tenant_id,
            email: email,
            invited_by_user_id: Some(by_user_id),
            access: access,
            token_hash: token_hash(&token),
            expires_at: new_expiry(),
        })
        .await?;

        Ok((invitation, token))
    }

    /// The organization's invitations still waiting to be accepted, soonest to expire first.
    pub async fn open_in(tenant_id: uuid::Uuid) -> laravel::Result<Vec<Self>> {
        Self::scoped(tenant_id)
            .filter(Self::status.eq(CreationRequestStatus::Pending) & Self::expires_at.gt(laravel::now().timestamp()))
            .order_by(Self::expires_at.asc())
            .get()
            .await
    }

    /// Whether `email` has an invitation to the organization still waiting to be accepted.
    pub async fn is_open_for(tenant_id: uuid::Uuid, email: &str) -> laravel::Result<bool> {
        Self::scoped(tenant_id)
            .filter(
                Self::email.eq(email)
                    & Self::status.eq(CreationRequestStatus::Pending)
                    & Self::expires_at.gt(laravel::now().timestamp()),
            )
            .exists()
            .await
    }

    /// The open invitation a link's token belongs to, or `None` for one that's unknown, used,
    /// revoked or expired, which are all told apart from nothing.
    pub async fn find_open(token: &str) -> laravel::Result<Option<Self>> {
        // Invitations are found by their token, before anyone is signed in or in an organization.
        let invitation = Self::unscoped()
            .filter(Self::token_hash.eq(token_hash(token)))
            .first()
            .await?;

        Ok(invitation.filter(Self::is_open))
    }

    pub fn is_open(&self) -> bool {
        self.status == CreationRequestStatus::Pending && self.expires_at > laravel::now().timestamp()
    }

    /// Refuses (`409`) once the invitation was accepted or revoked, or has expired.
    pub fn ensure_open(&self) -> laravel::Result<()> {
        if !self.is_open() {
            laravel::abort!(StatusCode::CONFLICT, crate::tr!("users.thisInvitationWasAlready"));
        }

        Ok(())
    }

    /// The open invitations to any of the organizations, soonest to expire first.
    pub async fn open_in_any(tenant_ids: &[uuid::Uuid]) -> laravel::Result<Vec<Self>> {
        // The platform's page lists every organization.
        Self::unscoped()
            .filter(
                Self::tenant_id.is_in(tenant_ids)
                    & Self::status.eq(CreationRequestStatus::Pending)
                    & Self::expires_at.gt(laravel::now().timestamp()),
            )
            .order_by(Self::expires_at.asc())
            .get()
            .await
    }

    /// The open invitations `email` has to any organization, soonest to expire first.
    pub async fn open_for(email: &str) -> laravel::Result<Vec<Self>> {
        // One person's invitations, across organizations, for the platform.
        Self::unscoped()
            .filter(
                Self::email.eq(email)
                    & Self::status.eq(CreationRequestStatus::Pending)
                    & Self::expires_at.gt(laravel::now().timestamp()),
            )
            .order_by(Self::expires_at.asc())
            .get()
            .await
    }

    /// Replaces the link with a new one that works for another week; the old link stops working.
    /// Returns the new token.
    pub async fn renew(&mut self) -> laravel::Result<String> {
        let token = new_token();
        self.token_hash = token_hash(&token);
        self.expires_at = new_expiry();
        Self::scoped(self.tenant_id)
            .filter(Self::id.eq(self.id))
            .update()
            .token_hash(self.token_hash.clone())
            .expires_at(self.expires_at)
            .await?;

        Ok(token)
    }

    pub async fn revoke(&self, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        Self::scoped(self.tenant_id)
            .filter(Self::id.eq(self.id))
            .update()
            .status(CreationRequestStatus::Revoked)
            .revoked_at(Some(laravel::now().timestamp()))
            .revoked_by_user_id(Some(by_user_id))
            .await?;

        Ok(())
    }

    /// Accepts the invitation, in one transaction: makes the account from `new_account` (the
    /// name and password the person chose) and the membership. If the email has an account by
    /// then, that account just joins, keeping its name and password. `None` when the invitation
    /// was used or revoked meanwhile, or there's no account and no `new_account` to make one.
    pub async fn accept(&self, new_account: Option<(&str, &Password)>) -> laravel::Result<Option<User>> {
        let new_account = match new_account {
            Some((name, password)) => Some((name.to_string(), hash::make(password).await?.into_string())),
            None => None,
        };

        db::transaction(async |_| {
            let existing = User::query().filter(User::email.eq(&self.email)).first().await?;
            if existing.is_none() && new_account.is_none() {
                return Ok(None);
            }

            let claimed = Self::scoped(self.tenant_id)
                .filter(Self::id.eq(self.id) & Self::status.eq(CreationRequestStatus::Pending))
                .update()
                .status(CreationRequestStatus::Accepted)
                .accepted_at(Some(laravel::now().timestamp()))
                .await?;
            if claimed == 0 {
                return Ok(None);
            }

            let user = match (existing, new_account.clone()) {
                (Some(user), _) => user,
                (None, Some((name, password_hash))) => {
                    create!(User {
                        name: name,
                        email: self.email.clone(),
                        // The link reached them at this address.
                        email_verified_at: laravel::now().timestamp(),
                        role: UserRole::Customer,
                        password: PasswordHash::from(password_hash.as_str()),
                    })
                    .await?
                }
                (None, None) => unreachable!("checked above"),
            };
            Self::scoped(self.tenant_id)
                .filter(Self::id.eq(self.id))
                .update()
                .accepted_user_id(Some(user.id))
                .await?;

            let removal = match self.access {
                InvitedAccess::Former => TenantUserRemoval::latest(self.tenant_id, user.id).await?,
                _ => None,
            };
            if TenantUser::is_member(self.tenant_id, user.id).await? {
                // Already in, so there's no membership to make.
            } else if let Some(removal) = removal {
                Box::pin(TenantUser::reactivate(&removal, self.invited_by_user_id)).await?;
            } else {
                create!(TenantUser {
                    tenant_id: self.tenant_id,
                    user_id: user.id,
                    role: "member",
                })
                .await?;
                UserLog::record(
                    user.id,
                    Some(self.tenant_id),
                    self.invited_by_user_id,
                    "membership.added",
                    Some(serde_json::json!({ "by": "Accepting an invitation" })),
                )
                .await?;
            }

            if self.access == InvitedAccess::Admin {
                let role = Box::pin(Role::ensure_admin(self.tenant_id)).await?;
                role.give(user.id).await?;
                UserLog::record(
                    user.id,
                    Some(self.tenant_id),
                    self.invited_by_user_id,
                    "role.assigned",
                    Some(serde_json::json!({ "role": role.name, "expires_at": null })),
                )
                .await?;
            }

            Ok(Some(user))
        })
        .await
    }
}

fn new_token() -> String {
    laravel::str::random(64)
}

fn token_hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn new_expiry() -> Timestamp {
    (laravel::now() + INVITATION_DAYS.days()).timestamp()
}

#[factory(UserCreationRequest)]
pub struct UserCreationRequestFactory;

impl UserCreationRequestFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<UserCreationRequest> {
        create!(UserCreationRequest {
            tenant: Tenant::factory(),
            email: fake.unique().email(),
            token_hash: token_hash(&new_token()),
            expires_at: new_expiry(),
        })
    }

    /// An invitation whose link works with `token`.
    pub fn with_token(self, token: &str) -> Self {
        let hash = token_hash(token);
        self.state(move |invitation, _| invitation.token_hash(hash.clone()))
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |invitation, _| invitation.tenant_id(tenant_id))
    }

    pub fn expired(self) -> Self {
        self.state(|invitation, _| invitation.expires_at((laravel::now() - 1.hours()).timestamp()))
    }
}
