use laravel::auth::{Authenticated, Authorizable};
use laravel::db::{self, col, sqlx::types::uuid};
use laravel::http::Query;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use super::Owner;
use crate::models::{ImpersonationLog, ImpersonationLogPolicy, User};
use crate::tenancy::current_tenant_id;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct ImpersonationLogsQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Matches the request's path.
    #[default]
    #[validate(max_length(200))]
    pub search: String,
    /// Only requests where this person impersonated, or was impersonated.
    pub person: Option<uuid::Uuid>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ImpersonationLogsPageProps {
    pub title: String,
    pub logs: Vec<ImpersonationLogItem>,
    /// Everyone who impersonated or was impersonated here, to filter by.
    pub people: Vec<Owner>,
    pub filters: ImpersonationLogsQuery,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ImpersonationLogItem {
    pub id: uuid::Uuid,
    pub impersonator: Owner,
    /// The person being impersonated.
    pub user: Owner,
    pub method: String,
    pub path: String,
    pub query_string: Option<String>,
    /// The matched route's pattern, such as `/workflows/{document_workflow}/start`.
    pub route: Option<String>,
    pub status: i32,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: String,
}

impl From<&ImpersonationLog> for ImpersonationLogItem {
    fn from(log: &ImpersonationLog) -> Self {
        ImpersonationLogItem {
            id: log.id,
            impersonator: Owner {
                id: log.impersonator_id,
                name: log.impersonator_name.clone(),
                email: log.impersonator_email.clone(),
            },
            user: Owner {
                id: log.user_id,
                name: log.user_name.clone(),
                email: log.user_email.clone(),
            },
            method: log.method.clone(),
            path: log.path.clone(),
            query_string: log.query_string.clone(),
            route: log.route.clone(),
            status: log.status,
            ip_address: log.ip_address.clone(),
            user_agent: log.user_agent.clone(),
            created_at: log.created_at.to_string(),
        }
    }
}

/// Every request made in the organization while someone was impersonating, newest first.
#[get(
    path = "/organization/impersonation-logs",
    group = Web,
    props = ImpersonationLogsPageProps,
    query = ImpersonationLogsQuery
)]
pub async fn handler(
    user: Authenticated<User>,
    Query(filters): Query<ImpersonationLogsQuery>,
) -> laravel::Result<Page> {
    user.authorize(ImpersonationLogPolicy::view_any, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

    let paginator = filtered(
        ImpersonationLog::query().filter(ImpersonationLog::tenant_id.eq(Some(tenant_id))),
        &filters.search,
        filters.person,
    )
    .paginate(50)
    .await?;

    Ok(inertia::render(
        "Organization/ImpersonationLogs",
        ImpersonationLogsPageProps {
            title: "Impersonation logs".to_string(),
            current_page: paginator.current_page(),
            last_page: paginator.last_page(),
            per_page: paginator.per_page(),
            total: paginator.total(),
            logs: paginator.into_items().iter().map(ImpersonationLogItem::from).collect(),
            people: people_in_logs(Some(tenant_id)).await?,
            filters,
        },
    ))
}

/// The logs matching the search and person, newest first.
pub(crate) fn filtered(
    logs: db::Builder<ImpersonationLog>,
    search: &str,
    person: Option<uuid::Uuid>,
) -> db::Builder<ImpersonationLog> {
    let search = search.trim();

    logs.filter((!search.is_empty()).then(|| ImpersonationLog::path.contains(search)))
        .filter(person.map(|id| ImpersonationLog::impersonator_id.eq(id) | ImpersonationLog::user_id.eq(id)))
        .order_by(ImpersonationLog::created_at.desc())
        .order_by(ImpersonationLog::id.desc())
}

/// Everyone in the logs of the tenant, or of every tenant, alphabetically.
pub(crate) async fn people_in_logs(tenant_id: Option<uuid::Uuid>) -> laravel::Result<Vec<Owner>> {
    let mut ids = Vec::new();

    for column in ["impersonator_id", "user_id"] {
        let rows: Vec<(uuid::Uuid, u64)> = db::table("impersonation_logs")
            .select((column, col("*").count()))
            .filter(tenant_id.map(|tenant_id| col("tenant_id").eq(tenant_id)))
            .group_by([column])
            .get()
            .await?;
        ids.extend(rows.into_iter().map(|(id, _)| id));
    }

    Ok(User::query()
        .filter(User::id.is_in(&ids))
        .order_by(User::name.asc())
        .get()
        .await?
        .iter()
        .map(Owner::from)
        .collect())
}
