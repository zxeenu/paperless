use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Document {
    pub id: i64,
    pub storage_key: String,
    pub original_filename: String,
    pub content_type: String,
    pub upload_started: Timestamp,
    pub upload_ended: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
