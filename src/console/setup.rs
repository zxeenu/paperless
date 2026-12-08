use std::env;

use aws_config::{BehaviorVersion, Region};
use aws_sdk_s3::{
    Client,
    config::Builder,
    types::{Event, NotificationConfiguration, QueueConfiguration},
};
use laravel::console::{Console, command};

/// Provision the application infrastructure.
#[command("setup")]
pub async fn setup(console: &mut Console) -> laravel::Result<()> {
    const NOTIFICATION_ID: &str = "paperless-document-uploads";

    let bucket = env::var("AWS_BUCKET")?;
    let region = env::var("AWS_DEFAULT_REGION").unwrap_or_else(|_| "us-east-1".to_string());
    let endpoint = env::var("AWS_ENDPOINT_URL_S3")?;

    let path_style = env::var("AWS_USE_PATH_STYLE_ENDPOINT")
        .unwrap_or_else(|_| "true".to_string())
        .parse::<bool>()?;

    let config = aws_config::defaults(BehaviorVersion::latest())
        .region(Region::new(region.clone()))
        .endpoint_url(endpoint)
        .load()
        .await;

    let s3_config = Builder::from(&config).force_path_style(path_style).build();

    let s3 = Client::from_conf(s3_config);

    // Ensure bucket exists.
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

    // Configure upload notifications.
    console.line("Configuring document upload notifications...");

    let existing = s3
        .get_bucket_notification_configuration()
        .bucket(&bucket)
        .send()
        .await?;

    let mut queues = existing.queue_configurations().to_vec();

    // Replace our own configuration without disturbing other subscriptions.
    queues.retain(|configuration| configuration.id() != Some(NOTIFICATION_ID));

    queues.push(
        QueueConfiguration::builder()
            .id(NOTIFICATION_ID)
            .queue_arn(format!("arn:rustfs:sqs:{region}:primary:webhook"))
            .events(Event::S3ObjectCreatedPut)
            .build()?,
    );

    let notification = NotificationConfiguration::builder()
        .set_queue_configurations(Some(queues))
        .build();

    s3.put_bucket_notification_configuration()
        .bucket(&bucket)
        .notification_configuration(notification)
        .send()
        .await?;

    console.line("Document upload notifications configured.");

    // Email is the one setup step that fails silently: the local mailers accept everything.
    let mailer = laravel::config().mail.default.clone();
    if laravel::config().app.env.is_production() && super::mail_test::LOCAL_MAILERS.contains(&mailer.as_str()) {
        console.warn(format!(
            "MAIL_MAILER is `{mailer}`, so no email reaches anyone: not notifications, password resets or registration codes. Set it to `resend` or `ses`, then check with `laravel mail:test you@example.com`."
        ));
    } else {
        console.line(format!("Email goes out through the `{mailer}` mailer."));
    }

    console.line("Paperless setup complete!");

    Ok(())
}
