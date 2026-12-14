use laravel::http::{Next, Request, Response, StatusCode, middleware};
use laravel::rate_limit::{self, Limit};

use crate::ops;
use crate::telegram::escape;
use crate::tenancy::current_tenant_id;

/// Tells the ops group when a request fails with a `500`, a panic included (the framework turns
/// one into a `500`). One alert per route an hour, and at most five an hour in all, so an outage
/// sends a few messages, not one per request. The request id finds the error in the logs.
#[middleware]
pub async fn alert_server_errors(request: Request, next: Next) -> Response {
    let route = request
        .current_route()
        .map_or_else(|| request.path().to_string(), |route| route.uri().to_string());
    let request_id = request.id().unwrap_or("unknown").to_string();

    let response = next.run(request).await;
    if response.status() == StatusCode::INTERNAL_SERVER_ERROR
        && let Err(error) = alert(&route, &request_id).await
    {
        tracing::warn!(%error, route, "Couldn't alert the ops group about a server error");
    }

    response
}

async fn alert(route: &str, request_id: &str) -> laravel::Result<()> {
    let key = format!("server-error:{route}");
    // The route's own hour first, so repeats of one failure don't use up the overall limit.
    if !ops::alert_is_due(&key).await?
        || rate_limit::attempt("ops-server-errors", Limit::per_hour(5))
            .await?
            .is_err()
    {
        return Ok(());
    }

    let organization = current_tenant_id().map_or_else(|| "none".to_string(), |id| id.to_string());
    ops::alert(
        &key,
        &format!(
            "🚨 <b>Server error</b>\n<code>{}</code>\nOrganization <code>{organization}</code>, request <code>{}</code>. Search the logs for the request id.",
            escape(route),
            escape(request_id)
        ),
    )
    .await
}
