use laravel::http::{Next, Request, Response, middleware};

use crate::origin::{Origin, set_current_origin};
use crate::text::clean_user_agent;

/// Keeps where the request came from, for audit entries it writes.
#[middleware]
pub async fn remember_origin(request: Request, next: Next) -> Response {
    set_current_origin(Origin {
        ip_address: request.ip().to_string(),
        user_agent: request.header("user-agent").map(clean_user_agent),
    });

    next.run(request).await
}
