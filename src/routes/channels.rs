use crate::impersonation::{self, IMPERSONATOR_SESSION_KEY};
use crate::live_updates;
use crate::models::{TenantUser, User};
use laravel::broadcast::{Channels, Member};
use laravel::db::sqlx::types::uuid;
use laravel::prelude::*;

/// Presence channels, so a connection can be closed when its person loses access (see
/// `live_updates`). The sign-in route for channels runs outside the app's route groups, so each
/// check refuses a disabled account itself.
pub fn routes(channels: &mut Channels) {
    channels.presence("users.{user}", own_user_channel);
    channels.presence("tenants.{tenant}.documents", tenant_members_channel);
    channels.presence("tenants.{tenant}.workflows", tenant_members_channel);
}

/// Each user's notifications are for them alone. They come from every organization they belong to,
/// so whoever impersonates them in one doesn't get them.
async fn own_user_channel(
    Params(user_id): Params<uuid::Uuid>,
    user: Authenticated<User>,
    session: Session,
) -> laravel::Result<Option<Member>> {
    if user.id != user_id || user.is_disabled() || session.has(IMPERSONATOR_SESSION_KEY) {
        return Ok(None);
    }

    live_updates::member(&user).map(Some)
}

/// Changes to an organization's documents and workflows are for its members. Only ids go out;
/// pages reload what each member may see.
async fn tenant_members_channel(
    Params(tenant_id): Params<uuid::Uuid>,
    user: Authenticated<User>,
    session: Session,
) -> laravel::Result<Option<Member>> {
    if user.is_disabled()
        || !impersonation::reaches(&session, Some(tenant_id))
        || !TenantUser::is_member(tenant_id, user.id).await?
    {
        return Ok(None);
    }

    live_updates::member(&user).map(Some)
}
