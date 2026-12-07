use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use crate::http::middleware::EnsureTenantOwnership;
use crate::models::Document;

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignaturePlacementDocument {
    pub id: uuid::Uuid,
    pub original_filename: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignaturePlacementPageProps {
    pub document: SignaturePlacementDocument,
}

#[get(
    path = "/documents/{document}/signature-placement",
    group = Web,
    props = SignaturePlacementPageProps,
    middleware(EnsureTenantOwnership::<Document>::new())
)]
pub async fn handler(Bound(document): Bound<Document>) -> laravel::Result<Page> {
    let props = SignaturePlacementPageProps {
        document: SignaturePlacementDocument {
            id: document.id,
            original_filename: document.original_filename,
        },
    };

    Ok(inertia::render("Documents/SignaturePlacement", props))
}
