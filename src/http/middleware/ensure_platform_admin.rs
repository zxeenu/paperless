use laravel::{
    auth::Auth,
    http::{Next, Request, Response, middleware},
};

use crate::models::{User, user_role::UserRole};

#[middleware]
pub async fn ensure_platform_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        laravel::abort!(401);
    };

    if user.role != UserRole::PlatformAdmin.as_str() {
        laravel::abort!(403);
    }

    Ok(next.run(request).await)
}
