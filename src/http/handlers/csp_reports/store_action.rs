use laravel::http::middleware::Throttle;
use laravel::http::{Request, StatusCode};
use route_macros::post;

/// The longest report logged; real ones are a few hundred bytes.
const MAX_REPORT_BYTES: usize = 4096;

/// A browser reporting something the Content-Security-Policy blocked, or would have. Logged as a
/// warning so it can be fixed before the policy is enforced. Anyone may send one, so it's
/// throttled per address and never stored.
#[post(
    path = "/csp-reports",
    group = Api,
    responses(StatusCode::NO_CONTENT),
    middleware(Throttle::per_minute(30).bucket("csp-reports"))
)]
pub async fn handler(request: Request) -> laravel::Result<StatusCode> {
    let report = request.content().map(|bytes| bytes.as_ref()).unwrap_or_default();
    let report = String::from_utf8_lossy(&report[..report.len().min(MAX_REPORT_BYTES)]);
    tracing::warn!(ip = %request.ip(), report = %report, "Content-Security-Policy violation");

    Ok(StatusCode::NO_CONTENT)
}
