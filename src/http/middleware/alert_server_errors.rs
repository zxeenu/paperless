use laravel::http::{Next, Request, Response, StatusCode, middleware};
use laravel::time::ToSpan;

use crate::config::domains::Domains;
use crate::http::cross_domain::url_on;
use crate::http::handlers::platform::logs::logs_page;
use crate::ops;
use crate::telegram::escape;
use crate::tenancy::current_tenant_id;

/// Server-error alerts in any one clock hour, across every route.
const ALERTS_AN_HOUR: i64 = 5;

/// Tells the ops group when a request fails with a `500`, a panic included (the framework turns
/// one into a `500`). One alert per route an hour, and at most five an hour in all, so an outage
/// sends a few messages, not one per request. The alert links to the request in the logs.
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
    if !ops::alert_is_due(&key).await? || !within_the_hours_limit().await? {
        return Ok(());
    }

    let organization = current_tenant_id().map_or_else(|| "none".to_string(), |id| id.to_string());
    let logs = format!(
        "{}?search={}",
        url_on(
            &laravel::config().app.url,
            &laravel::config().section::<Domains>().platform,
            &logs_page::path()
        ),
        urlencoding::encode(request_id)
    );
    ops::alert(
        &key,
        &format!(
            "🚨 <b>Server error</b>\n<code>{}</code>\nOrganization <code>{organization}</code>, request <code>{}</code>.\n<a href=\"{}\">Find it in the logs</a> (copied there within 15 minutes).",
            escape(route),
            escape(request_id),
            escape(&logs)
        ),
    )
    .await
}

/// Counts this alert against the hour's, in the same store as the alerts themselves, so the
/// limit holds while the database is down too.
pub async fn within_the_hours_limit() -> laravel::Result<bool> {
    let cache = ops::alert_cache()?;
    let key = format!("ops:server-errors:{}", laravel::now().strftime("%Y-%m-%dT%H"));
    cache.add(&key, 0, 1.hour()).await?;

    Ok(cache
        .increment(&key, 1)
        .await?
        .is_some_and(|count| count <= ALERTS_AN_HOUR))
}
