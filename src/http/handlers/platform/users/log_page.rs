use laravel::auth::Authenticated;
use laravel::http::Query;
use laravel::inertia::Page;
use laravel::routing::Bound;
use route_macros::get;

use crate::http::handlers::users::log_page::{UserLogPageProps, UserLogQuery, log_page};
use crate::models::{User, UserLog};

/// Every change to a user's account, in every organization, newest first.
#[get(path = "/platform/users/{user}/log", group = Platform, props = UserLogPageProps, query = UserLogQuery)]
pub async fn handler(
    _admin: Authenticated<User>,
    Bound(user): Bound<User>,
    Query(_): Query<UserLogQuery>,
) -> laravel::Result<Page> {
    let entries = UserLog::query().filter(UserLog::user_id.eq(user.id));

    log_page("Platform/Users/Log", &user, entries).await
}
