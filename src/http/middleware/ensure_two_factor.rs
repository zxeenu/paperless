use laravel::auth::Auth;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::impersonation::IMPERSONATOR_SESSION_KEY;
use crate::models::User;
use crate::tenancy::current_tenant_id;
use crate::two_factor;

/// Where someone sets up two-factor sign-in.
pub const SETUP_PATH: &str = "/settings/two-factor";

/// Sends someone who must have two-factor sign-in here (see [`two_factor::required`]), but hasn't
/// set it up, to set it up before anything else. An impersonated session is left alone: the
/// platform admin behind it already signed in with their own.
#[middleware]
pub async fn ensure_two_factor(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let impersonating = request
        .session()
        .ok()
        .and_then(|session| session.get::<uuid::Uuid>(IMPERSONATOR_SESSION_KEY))
        .is_some();

    if let Some(user) = auth.user().await?
        && !user.has_two_factor()
        && !impersonating
        && two_factor::required(&user, current_tenant_id()).await?
    {
        if request.wants_json() {
            laravel::abort!(StatusCode::FORBIDDEN, "Set up two-factor sign-in first.");
        }
        return Ok(Redirect::to(SETUP_PATH).into_response());
    }

    Ok(next.run(request).await)
}
