use laravel::auth::Auth;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::http::handlers::legal_acceptances;
use crate::impersonation;
use crate::legal::LegalLibrary;
use crate::models::User;

/// Who this session found had agreed to everything in force, and the versions in force then (their
/// hashes), so a request costs no query until another version takes effect.
const AGREED: &str = "legal.agreed";

/// Sends someone signed in who hasn't agreed to a version now in force (see
/// [`LegalLibrary::awaiting`]) to agree to it before anything else. An impersonated session is
/// left alone: a platform admin never agrees for someone.
#[middleware]
pub async fn ensure_legal_acceptance(
    auth: Auth<User>,
    library: Inject<LegalLibrary>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let in_force: Vec<String> = library
        .in_force()
        .iter()
        .map(|document| document.sha256.clone())
        .collect();
    if in_force.is_empty() || impersonation::impersonator_id(&request).is_some() {
        return Ok(next.run(request).await);
    }
    let Some(user) = auth.user().await? else {
        return Ok(next.run(request).await);
    };

    let session = request.session()?;
    if session.get::<(uuid::Uuid, Vec<String>)>(AGREED) == Some((user.id, in_force.clone())) {
        return Ok(next.run(request).await);
    }
    if library.awaiting(&user).await?.is_empty() {
        session.put(AGREED, (user.id, in_force));
        return Ok(next.run(request).await);
    }

    if request.wants_json() {
        laravel::abort!(StatusCode::FORBIDDEN, crate::tr!("legal.agreeToContinue"));
    }
    Ok(Redirect::to(legal_acceptances::create_page::path()).into_response())
}
