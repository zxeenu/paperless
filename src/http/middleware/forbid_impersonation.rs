use laravel::http::StatusCode;
use laravel::http::{Next, Request, Response, middleware};

use crate::impersonation;

/// Refuses actions only the real user may take, such as anything that stands in for their
/// signature, while someone impersonates them.
///
/// The only place these rules are enforced. Local development allows the actions, so they can be
/// tested by impersonating; the audit log still records the real user.
#[middleware]
pub async fn forbid_impersonation(request: Request, next: Next) -> laravel::Result<Response> {
    if impersonation::impersonator_id(&request).is_some() && !laravel::config().app.env.is_local() {
        laravel::abort!(StatusCode::FORBIDDEN, crate::tr!("auth.thisCantBeDone"));
    }

    Ok(next.run(request).await)
}
