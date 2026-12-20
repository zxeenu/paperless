use laravel::auth::Auth;
use laravel::db::sqlx::types::uuid;
use laravel::http::{Next, Request, Response, middleware};
use laravel::model::create;

use crate::impersonation::{IMPERSONATOR_SESSION_KEY, set_current_impersonator_id};
use crate::models::{ImpersonationLog, User};
use crate::tenancy::CurrentTenant;

/// Records every request made while impersonating, including refused ones, against the real user.
#[middleware]
pub async fn log_impersonation(
    auth: Auth<User>,
    tenant: Option<CurrentTenant>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let impersonator_id = request
        .session()
        .ok()
        .and_then(|session| session.get::<uuid::Uuid>(IMPERSONATOR_SESSION_KEY));

    let (Some(impersonator_id), Some(user)) = (impersonator_id, auth.user().await?) else {
        return Ok(next.run(request).await);
    };
    // Anything recorded during the request, or by jobs it dispatches, can name the real user.
    set_current_impersonator_id(impersonator_id);
    let (impersonator_name, impersonator_email) = match User::find(impersonator_id).await? {
        Some(impersonator) => (impersonator.name, impersonator.email),
        None => (impersonator_id.to_string(), String::new()),
    };

    let method = request.method().to_string();
    let path = request.path().to_string();
    let query = request.full_url().split_once('?').map(|(_, query)| query.to_string());
    let route = request.current_route().map(|route| route.uri().to_string());
    let ip_address = request.ip().to_string();
    let user_agent = request.header("user-agent").map(crate::text::clean_user_agent);

    let response = next.run(request).await;
    let status = response.status().as_u16();

    tracing::info!(%impersonator_id, user_id = %user.id, %method, %path, status, "Impersonated request");

    // The response stands even if the record can't be written; the log line above remains.
    if let Err(error) = create!(ImpersonationLog {
        tenant_id: tenant.map(|CurrentTenant(tenant)| tenant.id),
        impersonator_id: impersonator_id,
        user_id: user.id,
        impersonator_name: impersonator_name,
        impersonator_email: impersonator_email,
        user_name: user.name.clone(),
        user_email: user.email.clone(),
        method: method,
        path: path,
        query_string: query,
        route: route,
        status: i32::from(status),
        ip_address: Some(ip_address),
        user_agent: user_agent,
    })
    .await
    {
        tracing::error!(%error, %impersonator_id, user_id = %user.id, "Failed to record impersonated request");
    }

    Ok(response)
}
