use laravel::http::{Next, Request, Response, middleware};

use crate::registration::registration_open;

/// Sign-up exists only while the `registration` feature is on, and only on the platform domain.
#[middleware]
pub async fn ensure_registration_open(request: Request, next: Next) -> laravel::Result<Response> {
    if !registration_open(&request.host()).await? {
        laravel::abort!(404);
    }

    Ok(next.run(request).await)
}
