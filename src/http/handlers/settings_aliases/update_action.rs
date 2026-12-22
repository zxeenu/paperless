use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::ValidRequest;
use route_macros::put;
use serde_json::{Map, json};

use super::{UpdateAliasesRequest, names};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::user_log::change;
use crate::models::{Language, User, UserAlias, UserLog};
use crate::tenancy::CurrentTenant;

/// Sets the signed-in person's name in the languages their organization uses. Accounts are shared
/// across organizations, so nobody else may; names in other languages are left alone.
#[put(
    path = "/settings/aliases",
    group = Web,
    body = UpdateAliasesRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    tenant: Option<CurrentTenant>,
    inertia: Inertia,
    request: ValidRequest<UpdateAliasesRequest>,
) -> laravel::Result<HttpResponse> {
    let tenant_id = tenant.map(|CurrentTenant(tenant)| tenant.id);
    let offered = match tenant_id {
        Some(tenant_id) => Language::of_organization(tenant_id).await?,
        None => Vec::new(),
    };
    let names = names(&request.aliases, &offered)?;
    let current = UserAlias::of(user.id).await?;

    let mut changes = Map::new();
    for (language, name) in &names {
        if let Some(changed) = change(&current.get(&language.code).cloned(), name) {
            changes.insert(format!("Name in {}", language.name), changed);
        }
    }

    db::transaction(async |_| {
        for (language, name) in &names {
            UserAlias::set(user.id, &language.code, name.as_deref()).await?;
        }
        if !changes.is_empty() {
            UserLog::record(
                user.id,
                tenant_id,
                Some(user.id),
                "aliases.updated",
                Some(json!({ "changes": changes })),
            )
            .await?;
        }

        Ok(())
    })
    .await?;

    Ok(inertia
        .flash("message", Message::info(crate::tr!("settings.yourNamesAreSaved")))
        .back())
}
