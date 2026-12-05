use crate::models::Document;
use crate::tenancy::current_tenant_id;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use laravel::routing::Params;
use route_macros::get;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct SignaturePlacementParams {
    pub workflow_id: uuid::Uuid,
}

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
    path = "/documents/{workflow_id}/signature-placement",
    group = Web,
    props = SignaturePlacementPageProps
)]
pub async fn handler(Params(params): Params<SignaturePlacementParams>) -> laravel::Result<Page> {
    let props = SignaturePlacementPageProps {
        document: SignaturePlacementDocument {
            id: params.workflow_id,
            original_filename: "example.pdf".to_string(),
        },
    };

    Ok(inertia::render("Documents/SignaturePlacement", props))
}
