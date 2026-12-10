use laravel::http::StatusCode;
use laravel::{
    auth::Auth,
    http::{Next, Request, Response, middleware},
};

use crate::models::User;

#[middleware]
pub async fn ensure_platform_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        laravel::abort!(StatusCode::UNAUTHORIZED);
    };

    if !user.is_platform_admin() {
        laravel::abort!(StatusCode::FORBIDDEN);
    }

    Ok(next.run(request).await)
}
