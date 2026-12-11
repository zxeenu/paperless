use crate::models::{TenantUser, User};
use laravel::broadcast::Channels;
use laravel::db::sqlx::types::uuid;
use laravel::prelude::*;

pub fn routes(channels: &mut Channels) {
    channels.private("users.{user}", own_user_channel);
    channels.private("tenants.{tenant}.documents", tenant_members_channel);
    channels.private("tenants.{tenant}.workflows", tenant_members_channel);
}

/// Each user's notifications are for them alone.
async fn own_user_channel(Params(user_id): Params<uuid::Uuid>, user: Authenticated<User>) -> bool {
    user.id == user_id
}

/// Changes to an organization's documents and workflows are for its members. Only ids go out;
/// pages reload what each member may see.
async fn tenant_members_channel(
    Params(tenant_id): Params<uuid::Uuid>,
    user: Authenticated<User>,
) -> laravel::Result<bool> {
    TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.eq(user.id))
        .exists()
        .await
}
