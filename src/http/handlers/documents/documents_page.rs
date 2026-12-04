use crate::models::Document;
use crate::tenancy::current_tenant_id;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};

use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct DocumentListItem {
    pub id: uuid::Uuid,
    pub storage_key: String,
    pub original_filename: String,
    pub content_type: String,
    pub upload_started: String,
    pub upload_ended: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct DocumentsPageProps {
    pub laravel_version: String,
    pub welcome_text: String,
    pub title: String,
    pub documents: Vec<DocumentListItem>,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

#[get(path = "/documents", group = Web, props = DocumentsPageProps)]
pub async fn handler() -> laravel::Result<Page> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(500))?;

    let paginator = Document::query()
        .filter(Document::tenant_id.eq(tenant_id))
        .order_by(Document::upload_started.desc())
        .order_by(Document::id.desc())
        .paginate(25)
        .await?;

    let current_page = paginator.current_page();
    let last_page = paginator.last_page();
    let per_page = paginator.per_page();
    let total = paginator.total();

    let documents = paginator
        .into_items()
        .into_iter()
        .map(|document| DocumentListItem {
            id: document.id,
            storage_key: document.storage_key,
            original_filename: document.original_filename,
            content_type: document.content_type,
            upload_started: document.upload_started.to_string(),
            upload_ended: document.upload_ended.map(|date| date.to_string()),
        })
        .collect();

    let props = DocumentsPageProps {
        laravel_version: laravel::VERSION.to_string(),
        welcome_text: "Hello World I am finally here!".to_string(),
        title: "Documents".to_string(),
        documents,
        current_page,
        last_page,
        per_page,
        total,
    };

    Ok(inertia::render("Documents", props))
}
