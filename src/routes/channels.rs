use crate::models::Document;
use laravel::broadcast::Channels;

pub fn routes(channels: &mut Channels) {
    // TODO: need to auth check doc access
    // user: Authenticated<User> pass into the doc check function later
    channels.private("documents.{document}", |document: Document| async move {
        tracing::info!(
            document_id = document.id,
            storage_key = %document.storage_key,
            "Authorizing private document channel subscription"
        );

        true
    });
}
