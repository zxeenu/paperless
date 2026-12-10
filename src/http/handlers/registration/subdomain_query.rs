use laravel::http::Json;
use laravel::prelude::*;
use route_macros::get;
use serde::Serialize;

use crate::http::middleware::ensure_registration_open::ensure_registration_open;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::registration::{domain_for, subdomain_for, subdomain_problem};

#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct SubdomainQuery {
    #[default]
    pub name: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SubdomainResponse {
    pub subdomain: String,
    pub domain: String,
    /// Why the subdomain can't be used; `None` when it's free.
    pub problem: Option<String>,
}

/// The subdomain an organization name would get, and whether it's free, checked as people type.
#[get(
    path = "/register/subdomain",
    query = SubdomainQuery,
    group = Web,
    responses(StatusCode::OK),
    middleware(ensure_registration_open),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)
)]
pub async fn handler(Query(query): Query<SubdomainQuery>) -> laravel::Result<Json<SubdomainResponse>> {
    let subdomain = subdomain_for(&query.name);
    let problem = subdomain_problem(&subdomain).await?.map(str::to_string);

    Ok(Json(SubdomainResponse {
        domain: domain_for(&subdomain),
        subdomain,
        problem,
    }))
}
