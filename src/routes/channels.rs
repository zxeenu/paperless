use crate::models::{Document, User};
use laravel::broadcast::Channels;
use laravel::db::sqlx::types::uuid;
use laravel::prelude::*;

pub fn routes(channels: &mut Channels) {
    channels.private("users.{user}", own_user_channel);
    channels.private("documents.{document}", own_upload_channel);
}

/// Each user's notifications are for them alone.
async fn own_user_channel(Params(user_id): Params<uuid::Uuid>, user: Authenticated<User>) -> bool {
    user.id == user_id
}

/// Only the person uploading a document hears when its upload finishes; once it has, there's
/// nothing left to listen for.
async fn own_upload_channel(document: Document, user: Authenticated<User>) -> bool {
    document.upload_ended.is_none() && document.created_by_user_id == Some(user.id)
}
