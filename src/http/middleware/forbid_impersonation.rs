use laravel::http::StatusCode;
use laravel::http::{Next, Request, Response, middleware};

use crate::impersonation::IMPERSONATOR_SESSION_KEY;

/// Refuses actions only the real user may take, such as anything that stands in for their
/// signature, while someone impersonates them.
///
/// The only place these rules are enforced. Local development allows the actions, so they can be
/// tested by impersonating; the audit log still records the real user.
#[middleware]
pub async fn forbid_impersonation(request: Request, next: Next) -> laravel::Result<Response> {
    let impersonating = request
        .session()
        .is_ok_and(|session| session.has(IMPERSONATOR_SESSION_KEY));

    if impersonating && !laravel::config().app.env.is_local() {
        laravel::abort!(StatusCode::FORBIDDEN, "This can't be done while impersonating.");
    }

    Ok(next.run(request).await)
}
