use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Request;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::{Field, Rule, RuleError, Rules, Valid, ValidatesRequest, ValidationRule};
use route_macros::put;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{RecallApprovalPolicy, RecallApprovalScope, TenantPolicy, TenantUser, User};
use crate::tenancy::CurrentTenant;

#[laravel::input]
#[derive(schemars::JsonSchema)]
pub struct UpdateRecallPolicyRequest {
    #[validate(required)]
    pub scope: RecallApprovalScope,
    /// The members whose recalls need approval when `scope` is `selected`. Ignored for the other
    /// scopes, which keep the saved list, so switching back restores it.
    #[validate(max_items(500), distinct)]
    pub user_ids: Vec<uuid::Uuid>,
}

impl ValidatesRequest for UpdateRecallPolicyRequest {
    // Before validation, so only managers learn whether the ids they send are members.
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authorize(TenantPolicy::manage, ()).await?;

        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        if self.scope != RecallApprovalScope::Selected {
            return Ok(rules);
        }
        let tenant = CurrentTenant::of(request)?;

        Ok(rules.field(
            "user_ids",
            [
                Rule::required().message(crate::tr!("organization.chooseAtLeastOne")),
                Rule::custom(MembersOf {
                    tenant_id: tenant.id,
                    user_ids: self.user_ids.clone(),
                }),
            ],
        ))
    }
}

/// Every user id in the list belongs to a member of the organization. Not `exists` on each item,
/// whose errors would land on `user_ids.N`: the form shows one error under the whole picker.
struct MembersOf {
    tenant_id: uuid::Uuid,
    user_ids: Vec<uuid::Uuid>,
}

impl ValidationRule for MembersOf {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let members = TenantUser::query()
            .filter(TenantUser::tenant_id.eq(self.tenant_id) & TenantUser::user_id.is_in(&self.user_ids))
            .count()
            .await?;

        if usize::try_from(members).is_ok_and(|members| members == self.user_ids.len()) {
            Ok(())
        } else {
            Err(field.reject(crate::tr!("organization.everyoneChosenMustBe")))
        }
    }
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
    CurrentTenant(tenant): CurrentTenant,
    inertia: Inertia,
    Valid(request): Valid<UpdateRecallPolicyRequest>,
) -> laravel::Result<HttpResponse> {
    RecallApprovalPolicy::set(tenant.id, request.scope, &request.user_ids, user.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("organization.recallApprovalIsUpdated")),
        )
        .back())
}
