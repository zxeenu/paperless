use laravel::auth::{Authenticated, Authorizable};
use laravel::db::{self, sqlx::types::uuid};
use laravel::http::{Query, StatusCode};
use laravel::inertia::{self, Page};
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use crate::models::{TenantUser, TenantUserRemoval, User, UserLog, UserPolicy};
use crate::tenancy::current_tenant_id;

#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct UserLogQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct UserLogPageProps {
    pub title: String,
    pub user: UserLogSubject,
    pub entries: Vec<UserLogEntry>,
    pub current_page: u64,
    pub last_page: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct UserLogSubject {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
}

/// One change to the account, as it was recorded.
#[derive(Serialize, schemars::JsonSchema)]
pub struct UserLogEntry {
    pub id: uuid::Uuid,
    /// Such as `role.assigned`.
    pub action: String,
    /// What happened, in a few words.
    pub summary: String,
    /// What changed, one line each.
    pub details: Vec<String>,
    /// Who did it, as they were called then; `None` when the system did.
    pub actor_name: Option<String>,
    /// Who really did it, while impersonating `actor_name`.
    pub impersonator_name: Option<String>,
    /// The organization it happened in; `None` for the account itself.
    pub organization: Option<String>,
    pub created_at: String,
}

impl From<&UserLog> for UserLogEntry {
    fn from(log: &UserLog) -> Self {
        UserLogEntry {
            id: log.id,
            action: log.action.clone(),
            summary: log.summary(),
            details: log.details(),
            actor_name: log.actor_name.clone(),
            impersonator_name: log.impersonator_name.clone(),
            organization: log.tenant_name.clone(),
            created_at: log.created_at.to_string(),
        }
    }
}

/// A page of `user`'s log, newest first, from `entries`; the request's `page` picks which.
pub async fn log_page(component: &str, user: &User, entries: db::Builder<UserLog>) -> laravel::Result<Page> {
    let paginator = entries
        .order_by(UserLog::created_at.desc())
        .order_by(UserLog::id.desc())
        .paginate(50)
        .await?;
    let current_page = paginator.current_page();
    let last_page = paginator.last_page();

    Ok(inertia::render(
        component,
        UserLogPageProps {
            title: format!("{}'s log", user.name),
            user: UserLogSubject {
                id: user.id,
                name: user.name.clone(),
                email: user.email.clone(),
            },
            entries: paginator.into_items().iter().map(UserLogEntry::from).collect(),
            current_page,
            last_page,
        },
    ))
}

/// Every change to a member's account made in this organization, and to the account itself
/// (name, password, sign-in, two-factor), newest first. For those who manage users, about members
/// and former members.
#[get(path = "/users/{user}/log", group = Web, props = UserLogPageProps, query = UserLogQuery)]
pub async fn handler(
    viewer: Authenticated<User>,
    Bound(user): Bound<User>,
    Query(_): Query<UserLogQuery>,
) -> laravel::Result<Page> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    let known_here = TenantUser::is_member(tenant_id, user.id).await?
        || TenantUserRemoval::query()
            .filter(TenantUserRemoval::tenant_id.eq(tenant_id) & TenantUserRemoval::user_id.eq(user.id))
            .exists()
            .await?;
    if !known_here {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    let entries = UserLog::query()
        .filter(UserLog::user_id.eq(user.id) & (UserLog::tenant_id.eq(tenant_id) | UserLog::tenant_id.is_null()));

    log_page("Users/Log", &user, entries).await
}
