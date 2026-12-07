use laravel::{
    auth::Auth,
    http::{Next, Request, Response, middleware},
};

use crate::models::User;

#[middleware]
pub async fn ensure_platform_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        laravel::abort!(401);
    };

    if !user.is_platform_admin() {
        laravel::abort!(403);
    }

    Ok(next.run(request).await)
}
