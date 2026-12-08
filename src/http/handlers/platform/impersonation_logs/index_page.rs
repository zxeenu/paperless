use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::organization::Owner;
use crate::http::handlers::organization::impersonation_logs_page::{ImpersonationLogItem, filtered, people_in_logs};
use crate::http::handlers::platform::TenantOption;
use crate::models::{ImpersonationLog, Tenant, User};

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformImpersonationLogsQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Matches the request's path.
    #[default]
    #[validate(max_length(200))]
    pub search: String,
    /// Only requests where this person impersonated, or was impersonated.
    pub person: Option<uuid::Uuid>,
    /// Only requests made in this organization.
    pub tenant_id: Option<uuid::Uuid>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformImpersonationLogsPageProps {
    pub title: String,
    pub logs: Vec<PlatformImpersonationLogItem>,
    pub people: Vec<Owner>,
    pub tenant_options: Vec<TenantOption>,
    pub filters: PlatformImpersonationLogsQuery,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformImpersonationLogItem {
    #[serde(flatten)]
    pub log: ImpersonationLogItem,
    /// Where the request was made; `None` on the platform domain.
    pub tenant: Option<TenantOption>,
}

/// Every request made while impersonating, across every organization, newest first.
#[get(
    path = "/platform/impersonation-logs",
    group = Platform,
    props = PlatformImpersonationLogsPageProps,
    query = PlatformImpersonationLogsQuery
)]
pub async fn handler(
    _admin: Authenticated<User>,
    Query(filters): Query<PlatformImpersonationLogsQuery>,
) -> laravel::Result<Page> {
    let tenants = Tenant::query().order_by(Tenant::name.asc()).get().await?;

    let paginator = filtered(
        ImpersonationLog::query().filter(
            filters
                .tenant_id
                .map(|tenant_id| ImpersonationLog::tenant_id.eq(Some(tenant_id))),
        ),
        &filters.search,
        filters.person,
    )
    .paginate(50)
    .await?;

    Ok(inertia::render(
        "Platform/ImpersonationLogs/Index",
        PlatformImpersonationLogsPageProps {
            title: "Impersonation logs".to_string(),
            current_page: paginator.current_page(),
            last_page: paginator.last_page(),
            per_page: paginator.per_page(),
            total: paginator.total(),
            logs: paginator
                .into_items()
                .iter()
                .map(|log| PlatformImpersonationLogItem {
                    log: ImpersonationLogItem::from(log),
                    tenant: log
                        .tenant_id
                        .and_then(|tenant_id| tenants.iter().find(|tenant| tenant.id == tenant_id))
                        .map(TenantOption::from),
                })
                .collect(),
            people: people_in_logs(filters.tenant_id).await?,
            tenant_options: tenants.iter().map(TenantOption::from).collect(),
            filters,
        },
    ))
}
