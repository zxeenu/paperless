use laravel::broadcast::Channels;

use crate::models::Document;

pub fn routes(channels: &mut Channels) {
    channels.private("documents.{document}", document);
}

// TODO: need to auth check doc access
// user: Authenticated<User> pass into the doc check function later
async fn document(document: Document) -> bool {
    tracing::info!(
        document_id = document.id,
        storage_key = %document.storage_key,
        "Authorizing private document channel subscription"
    );

    true
}
