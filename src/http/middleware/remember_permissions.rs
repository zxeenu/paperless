use laravel::context;
use laravel::http::{Method, Next, Request, Response, middleware};

use crate::models::user::READ_ONLY_REQUEST;

/// Lets a request that only reads remember each person's permissions once it has looked them
/// up, so a page that checks a policy for every row asks the database once. GET and HEAD
/// handlers never change grants.
#[middleware]
pub async fn remember_permissions(request: Request, next: Next) -> Response {
    if matches!(*request.method(), Method::GET | Method::HEAD) {
        context::add_hidden(READ_ONLY_REQUEST, true);
    }

    next.run(request).await
}
