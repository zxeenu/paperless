use laravel::http::middleware::Throttle;
use laravel::http::{Request, StatusCode};
use route_macros::post;

use crate::models::{CspReport, CspViolation};
use crate::text;

/// A browser reporting something the Content-Security-Policy blocked, or would have. Each kind is
/// stored once and counted (`csp_violations`), and the ops group is alerted to new kinds. Anyone
/// may send one, so it's throttled per address, and what isn't a report is ignored.
#[post(
    path = "/csp-reports",
    group = Api,
    responses(StatusCode::NO_CONTENT),
    middleware(Throttle::per_minute(30).bucket("csp-reports"))
)]
pub async fn handler(request: Request) -> laravel::Result<StatusCode> {
    let body = request.content().map(|bytes| bytes.to_vec()).unwrap_or_default();
    let Some(report) = CspReport::parse(&body) else {
        return Ok(StatusCode::NO_CONTENT);
    };

    tracing::warn!(
        directive = %report.directive,
        blocked = %report.blocked,
        page = %report.page,
        "Content-Security-Policy violation"
    );
    let user_agent = request.header("user-agent").map(text::clean_user_agent);
    CspViolation::record(report, &body, Some(request.ip().to_string()), user_agent).await?;

    Ok(StatusCode::NO_CONTENT)
}
