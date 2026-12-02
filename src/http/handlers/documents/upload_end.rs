use std::env;

use laravel::{http::Request, validation::Validate};
use serde::Deserialize;

#[derive(Deserialize, Validate)]
pub struct UploadEndRequest {
    #[serde(rename = "Records")]
    pub records: Vec<UploadEventRecord>,
}

#[derive(Deserialize, Validate)]
#[serde(rename_all = "camelCase")]
pub struct UploadEventRecord {
    pub event_name: String,
    pub s3: S3Event,
}

#[derive(Deserialize, Validate)]
pub struct S3Event {
    pub bucket: S3Bucket,
    pub object: S3Object,
}

#[derive(Deserialize, Validate)]
pub struct S3Bucket {
    pub name: String,
}

#[derive(Deserialize, Validate)]
pub struct S3Object {
    pub key: String,
}

pub async fn handler(request: Request) -> laravel::Result<()> {
    let token = env::var("RUSTFS_WEBHOOK_TOKEN")?;
    let authorization = request.header("authorization").unwrap_or_default();

    if authorization != format!("Bearer {token}") {
        laravel::abort!(401);
    }

    let input = request.parse::<UploadEndRequest>()?;

    for record in input.records {
        if !record.event_name.starts_with("s3:ObjectCreated:") {
            continue;
        }

        if record.s3.bucket.name != env::var("AWS_BUCKET")? {
            continue;
        }

        let key = urlencoding::decode(&record.s3.object.key)
            .map_err(|_| laravel::abort(400))?
            .into_owned();

        if !key.starts_with("documents/") {
            continue;
        }

        tracing::info!("Document uploaded: {key}");

        // TODO: Verify object and create database record.
    }

    Ok(())
}
