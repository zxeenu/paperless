use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::http::{Next, Request, Response, middleware};

use crate::models::User;

/// Signs out a user a platform admin has disabled, ending any session they still had.
#[middleware]
pub async fn ensure_user_enabled(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && user.is_disabled()
    {
        auth.logout().await?;
        laravel::abort!(StatusCode::FORBIDDEN, crate::tr!("auth.thisAccountHasBeen"));
    }

    Ok(next.run(request).await)
}
