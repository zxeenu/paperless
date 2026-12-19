use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::models::User;
use laravel::auth::Auth;
use laravel::prelude::*;
use route_macros::post;

/// Signs the user out, ending any impersonation along with the session.
#[post(
    path = "/logout",
    group = Web,
    without_middleware(ensure_tenant_membership, ensure_two_factor),
    responses(StatusCode::FOUND),
)]
pub async fn handler(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to(super::login_page::path()))
}
