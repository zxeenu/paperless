use std::env;

use aws_config::{BehaviorVersion, Region};
use aws_sdk_s3::{Client, config::Builder};
use laravel::console::{Console, command};

/// Provision the application infrastructure.
#[command("setup")]
pub async fn setup(console: &mut Console) -> laravel::Result<()> {
    let bucket = env::var("AWS_BUCKET")?;
    let region = env::var("AWS_DEFAULT_REGION").unwrap_or_else(|_| "us-east-1".to_string());
    let endpoint = env::var("AWS_ENDPOINT_URL_S3")?;

    let path_style = env::var("AWS_USE_PATH_STYLE_ENDPOINT")
        .unwrap_or_else(|_| "true".to_string())
        .parse::<bool>()?;

    let config = aws_config::defaults(BehaviorVersion::latest())
        .region(Region::new(region))
        .endpoint_url(endpoint)
        .load()
        .await;

    let s3_config = Builder::from(&config).force_path_style(path_style).build();

    let s3 = Client::from_conf(s3_config);

    console.line(format!("Checking storage bucket '{bucket}'..."));

    match s3.head_bucket().bucket(&bucket).send().await {
        Ok(_) => {
            console.line(format!("Bucket '{bucket}' already exists."));
        }
        Err(error) => {
            let missing = error.as_service_error().is_some_and(|error| error.is_not_found());

            if !missing {
                return Err(error.into());
            }

            console.line(format!("Creating bucket '{bucket}'..."));

            s3.create_bucket().bucket(&bucket).send().await?;

            console.line(format!("Bucket '{bucket}' created."));
        }
    }

    console.line("Paperless setup complete!");

    Ok(())
}
