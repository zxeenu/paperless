use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::Valid;
use route_macros::put;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{RecallApprovalPolicy, RecallApprovalScope, TenantPolicy, TenantUser, User};
use crate::tenancy::current_tenant_id;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateRecallPolicyRequest {
    #[validate(required)]
    pub scope: RecallApprovalScope,
    /// The members whose recalls need approval when `scope` is `selected`. Kept for the other
    /// scopes, so switching back restores the list.
    #[validate(max_items(500), distinct)]
    pub user_ids: Vec<uuid::Uuid>,
}

/// Sets whose recalls need approval: nobody, everyone, or selected members.
#[put(
    path = "/organization/recall-policy",
    group = Web,
    body = UpdateRecallPolicyRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Valid(request): Valid<UpdateRecallPolicyRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

    for &user_id in &request.user_ids {
        if !TenantUser::is_member(tenant_id, user_id).await? {
            laravel::abort!(
                StatusCode::UNPROCESSABLE_ENTITY,
                crate::tr!("organization.everyoneChosenMustBe")
            );
        }
    }
    if request.scope == RecallApprovalScope::Selected && request.user_ids.is_empty() {
        laravel::abort!(
            StatusCode::UNPROCESSABLE_ENTITY,
            crate::tr!("organization.chooseAtLeastOne")
        );
    }

    RecallApprovalPolicy::set(tenant_id, request.scope, &request.user_ids, user.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("organization.recallApprovalIsUpdated")),
        )
        .back())
}
