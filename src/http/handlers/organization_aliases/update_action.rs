use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::ValidRequest;
use route_macros::put;

use crate::http::handlers::settings_aliases::{UpdateAliasesRequest, names};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Language, TenantAlias, TenantPolicy, User};
use crate::tenancy::CurrentTenant;

/// Sets the organization's name in the languages it uses; names in other languages are left
/// alone. Only those who manage the organization may.
#[put(
    path = "/organization/aliases",
    group = Web,
    body = UpdateAliasesRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    inertia: Inertia,
    request: ValidRequest<UpdateAliasesRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;

    let offered = Language::of_organization(tenant.id).await?;
    let names = names(&request.aliases, &offered)?;

    db::transaction(async |_| {
        for (language, name) in &names {
            TenantAlias::set(tenant.id, &language.code, name.as_deref()).await?;
        }

        Ok(())
    })
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("organization.theOrganizationsNamesAre")),
        )
        .back())
}
