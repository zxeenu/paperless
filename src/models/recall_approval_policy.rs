use laravel::Enum;
use laravel::db::{self, sqlx::types::uuid};
use laravel::model::{BelongsTo, create, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::models::{Tenant, User};

/// Whose recalls wait for someone allowed to decide recall requests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecallApprovalScope {
    /// Creators recall their workflows straight away.
    #[default]
    Off,
    Everyone,
    /// Only the members listed in [`RecallApprovalMember`].
    Selected,
}

/// An organization's rule for recalls. Without a row, nobody needs approval.
#[tenant_owned]
#[model(table = "recall_approval_policies")]
pub struct RecallApprovalPolicy {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub scope: RecallApprovalScope,
    pub updated_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
}

/// A member whose recalls need approval while the organization's scope is `selected`.
#[tenant_owned]
#[model]
pub struct RecallApprovalMember {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl RecallApprovalPolicy {
    /// The organization's scope, and the members it lists. The list is kept while the scope is
    /// something else, so switching back to `selected` restores it.
    pub async fn of(tenant_id: uuid::Uuid) -> laravel::Result<(RecallApprovalScope, Vec<uuid::Uuid>)> {
        let scope = Self::current_scope(tenant_id).await?;
        let members = RecallApprovalMember::scoped(tenant_id)
            .pluck(RecallApprovalMember::user_id)
            .await?;

        Ok((scope, members))
    }

    async fn current_scope(tenant_id: uuid::Uuid) -> laravel::Result<RecallApprovalScope> {
        Ok(RecallApprovalPolicy::scoped(tenant_id)
            .first()
            .await?
            .map(|policy| policy.scope)
            .unwrap_or_default())
    }

    /// Whether a recall by `user_id` in the organization has to be approved first.
    pub async fn requires_approval(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<bool> {
        let scope = Self::current_scope(tenant_id).await?;

        Ok(match scope {
            RecallApprovalScope::Off => false,
            RecallApprovalScope::Everyone => true,
            RecallApprovalScope::Selected => {
                RecallApprovalMember::scoped(tenant_id)
                    .filter(RecallApprovalMember::user_id.eq(user_id))
                    .exists()
                    .await?
            }
        })
    }

    /// Replaces the organization's scope, and its member list when the scope is `selected`. Other
    /// scopes keep the list as it is, so switching back restores it.
    pub async fn set(
        tenant_id: uuid::Uuid,
        scope: RecallApprovalScope,
        user_ids: &[uuid::Uuid],
        by_user_id: uuid::Uuid,
    ) -> laravel::Result<()> {
        db::transaction(async |_| {
            match RecallApprovalPolicy::scoped(tenant_id).first().await? {
                Some(mut policy) => {
                    policy
                        .update()
                        .scope(scope)
                        .updated_by_user_id(Some(by_user_id))
                        .await?;
                }
                None => {
                    create!(RecallApprovalPolicy {
                        tenant_id: tenant_id,
                        scope: scope,
                        updated_by_user_id: Some(by_user_id),
                    })
                    .await?;
                }
            }

            if scope == RecallApprovalScope::Selected {
                RecallApprovalMember::scoped(tenant_id).delete().await?;
                for &user_id in user_ids {
                    create!(RecallApprovalMember {
                        tenant_id: tenant_id,
                        user_id: user_id,
                    })
                    .await?;
                }
            }

            Ok(())
        })
        .await
    }
}
