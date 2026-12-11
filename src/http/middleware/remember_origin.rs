use laravel::http::{Next, Request, Response, middleware};

use crate::origin::{Origin, set_current_origin};

/// The longest browser description kept; real ones are well under it.
const MAX_USER_AGENT: usize = 512;

/// Keeps where the request came from, for audit entries it writes.
#[middleware]
pub async fn remember_origin(request: Request, next: Next) -> Response {
    set_current_origin(Origin {
        ip_address: request.ip().to_string(),
        user_agent: request
            .header("user-agent")
            .map(|agent| agent.chars().take(MAX_USER_AGENT).collect()),
    });

    next.run(request).await
}
