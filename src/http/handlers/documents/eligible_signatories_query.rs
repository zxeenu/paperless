use laravel::http::StatusCode;
use laravel::{
    db::{self, col, sqlx::types::uuid},
    http::{Json, Query},
};
use laravel_openapi::schemars;
use route_macros::get;
use serde::Serialize;

use crate::tenancy::current_tenant_id;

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

#[get(path = "/eligible-signatories", group = Web, responses(StatusCode::OK), query = EligibleSignatoriesQuery,)]
pub async fn handler(
    Query(params): Query<EligibleSignatoriesQuery>,
) -> laravel::Result<Json<EligibleSignatoriesResponse>> {
    let tenant_id = match current_tenant_id() {
        Some(id) => id,
        None => laravel::abort!(StatusCode::INTERNAL_SERVER_ERROR),
    };

    let search = params
        .search
        .map(|search| search.trim().to_string())
        .filter(|search| !search.is_empty());

    let mut query = db::table("users")
        .join("tenant_users", col("tenant_users.user_id").eq(col("users.id")))
        .select(["users.id", "users.name", "users.email"])
        .filter(col("tenant_users.tenant_id").eq(tenant_id));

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
