use laravel::auth::Authenticated;
use laravel::http::{Query, StatusCode};
use laravel_openapi::schemars;
use route_macros::get;

use crate::models::User;

#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct TestErrorQuery {
    /// Panic rather than return an error, to see how a panic is caught and logged.
    #[default]
    pub panic: bool,
}

/// Fails on purpose, so a platform admin can see what a server error logs and alerts. Only in
/// local development; anywhere else it doesn't exist.
#[get(
    path = "/platform/test-error",
    group = Platform,
    query = TestErrorQuery,
    responses(StatusCode::NOT_FOUND, StatusCode::INTERNAL_SERVER_ERROR)
)]
pub async fn handler(admin: Authenticated<User>, Query(params): Query<TestErrorQuery>) -> laravel::Result<String> {
    if !laravel::config().app.env.is_local() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    if params.panic {
        panic!("A test panic, asked for by {} from Local tools.", admin.email);
    }

    Err(laravel::Error::msg(format!(
        "A test error, asked for by {} from Local tools.",
        admin.email
    )))
}
