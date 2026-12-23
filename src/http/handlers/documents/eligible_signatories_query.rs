use laravel::{
    db::{self, col, sqlx::types::uuid},
    http::{Json, Query},
};
use laravel_openapi::schemars;
use route_macros::get;
use serde::Serialize;

use crate::tenancy::CurrentTenant;

#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct EligibleSignatoriesQuery {
    pub search: Option<String>,
}

#[derive(db::FromRow, Serialize, schemars::JsonSchema)]
pub struct EligibleSignatory {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct EligibleSignatoriesResponse {
    pub signatories: Vec<EligibleSignatory>,
    pub search: Option<String>,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

/// The organization's members who can be chosen as signatories, searched by name or email.
#[get(path = "/eligible-signatories", group = Web, responses(StatusCode::OK), query = EligibleSignatoriesQuery,)]
pub async fn handler(
    CurrentTenant(tenant): CurrentTenant,
    Query(params): Query<EligibleSignatoriesQuery>,
) -> laravel::Result<Json<EligibleSignatoriesResponse>> {
    let search = params
        .search
        .map(|search| search.trim().to_string())
        .filter(|search| !search.is_empty());

    let mut query = db::table("users")
        .join("tenant_users", col("tenant_users.user_id").eq(col("users.id")))
        .select(["users.id", "users.name", "users.email"])
        .filter(col("tenant_users.tenant_id").eq(tenant.id));

    if let Some(search) = &search {
        query = query.filter(col("users.name").contains(search) | col("users.email").contains(search));
    }

    let paginator = query.order_by("users.name").order_by("users.id").paginate(25).await?;

    let current_page = paginator.current_page();
    let last_page = paginator.last_page();
    let per_page = paginator.per_page();
    let total = paginator.total();

    let signatories = paginator.into_items();

    Ok(Json(EligibleSignatoriesResponse {
        signatories,
        search,
        current_page,
        last_page,
        per_page,
        total,
    }))
}
