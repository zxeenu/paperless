use laravel::auth::{Auth, Authenticated};
use laravel::db::sqlx::types::uuid;
use laravel::prelude::*;
use route_macros::delete;

use crate::impersonation::IMPERSONATOR_SESSION_KEY;
use crate::models::User;

/// Switches back to the user who started impersonating.
#[delete(path = "/impersonation", group = Web, responses(302, 409))]
pub async fn handler(
    auth: Auth<User>,
    impersonated: Authenticated<User>,
    session: Session,
) -> laravel::Result<Redirect> {
    let Some(impersonator_id) = session.pull::<uuid::Uuid>(IMPERSONATOR_SESSION_KEY) else {
        laravel::abort!(409, "You aren't impersonating anyone.");
    };

    let impersonator = User::find_or_fail(impersonator_id).await?;

    tracing::info!(impersonator_id = %impersonator.id, user_id = %impersonated.id, "Impersonation stopped");

    auth.login(&impersonator).await?;

    Ok(Redirect::to("/users"))
}
