//! Sending a stored PDF to the browser. Files up to [`STREAM_LIMIT_BYTES`] stream through the app;
//! larger ones get a storage link signed for [`LINK_LIFETIME`], with the same headers, so the app
//! doesn't carry every byte of a big file. Either way the caller has checked access and logged
//! the request first.

use std::collections::BTreeMap;
use std::time::Duration;

use aws_sdk_s3::config::{BehaviorVersion, Credentials, Region};
use aws_sdk_s3::presigning::PresigningConfig;
use laravel::config::Section;
use laravel::container::singleton;
use laravel::http::{IntoResponse, Redirect, Response};
use laravel::storage;
use laravel::time::ToSpan;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::config::object_storage::ObjectStorage;
use crate::models::Document;

/// The largest file streamed through the app; anything bigger gets a short-lived storage link.
pub const STREAM_LIMIT_BYTES: i64 = 25 * 1024 * 1024;

/// How long a storage link works: long enough for the browser to follow the redirect.
pub const LINK_LIFETIME: Duration = Duration::from_secs(60);

/// What may stay unescaped in `filename*` (RFC 5987's `attr-char`).
const ATTR_CHAR: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'!')
    .remove(b'#')
    .remove(b'$')
    .remove(b'&')
    .remove(b'+')
    .remove(b'-')
    .remove(b'.')
    .remove(b'^')
    .remove(b'_')
    .remove(b'`')
    .remove(b'|')
    .remove(b'~');

/// `file`'s PDF, shown in the browser or, when `download`, saved under its name.
pub async fn serve(file: &Document, download: bool) -> laravel::Result<Response> {
    if file.size_bytes.unwrap_or_default() <= STREAM_LIMIT_BYTES {
        let response = if download {
            storage::download(&file.storage_key)?
        } else {
            storage::response(&file.storage_key)?
        };
        return Ok(response
            .name(file.original_filename.clone())
            .content_type("application/pdf")
            .into_response());
    }

    let url = laravel::resolve::<Links>()
        .await?
        .pdf(&file.storage_key, &file.original_filename, download)
        .await?;
    Ok(Redirect::to(url).into_response())
}

/// A `Content-Disposition` naming the file: an ASCII `filename` for old clients and the exact
/// name in `filename*`.
pub fn content_disposition(name: &str, download: bool) -> String {
    let kind = if download { "attachment" } else { "inline" };
    let fallback: String = name
        .chars()
        .map(|character| match character {
            ' '..='~' if character != '"' && character != '\\' => character,
            _ => '_',
        })
        .collect();
    let exact = utf8_percent_encode(name, ATTR_CHAR);

    format!("{kind}; filename=\"{fallback}\"; filename*=UTF-8''{exact}")
}

/// How long an upload link works: the browser starts the upload as soon as it has it.
pub const UPLOAD_LINK_LIFETIME: Duration = Duration::from_secs(300);

/// Where and how the browser uploads a file straight to storage.
#[derive(Debug)]
pub struct SignedUpload {
    pub url: String,
    pub method: String,
    /// What the browser must send with it. Not `Content-Length`, which browsers set themselves.
    pub headers: BTreeMap<String, String>,
}

/// Signs storage links for large downloads, and for uploads.
pub struct Links {
    s3: Option<(aws_sdk_s3::Client, String)>,
}

#[singleton]
async fn links(config: Section<ObjectStorage>) -> laravel::Result<Links> {
    Ok(Links::new(&config))
}

impl Links {
    /// Signs with the bucket's credentials; without them (the tests), falls back to the
    /// framework's temporary URL, which can't set response headers.
    pub fn new(config: &ObjectStorage) -> Self {
        let key = config.access_key_id.clone().unwrap_or_default();
        let secret = config.secret_access_key.clone().unwrap_or_default();
        if key.is_empty() || secret.is_empty() {
            return Self { s3: None };
        }

        let mut s3 = aws_sdk_s3::Config::builder()
            .behavior_version(BehaviorVersion::latest())
            .region(Region::new(config.region.clone()))
            .credentials_provider(Credentials::new(key, secret, None, None, "paperless"))
            .force_path_style(config.path_style);
        if let Some(endpoint) = config.endpoint.as_deref().filter(|endpoint| !endpoint.is_empty()) {
            s3 = s3.endpoint_url(endpoint);
        }

        Self {
            s3: Some((aws_sdk_s3::Client::from_conf(s3.build()), config.bucket.clone())),
        }
    }

    /// A link to the PDF at `key`, valid for [`LINK_LIFETIME`], that storage serves as
    /// `application/pdf`, named `name`, and not to be cached.
    pub async fn pdf(&self, key: &str, name: &str, download: bool) -> laravel::Result<String> {
        let Some((client, bucket)) = &self.s3 else {
            return storage::temporary_url(key, (LINK_LIFETIME.as_secs() as i64).seconds()).await;
        };

        let request = client
            .get_object()
            .bucket(bucket)
            .key(key)
            .response_content_type("application/pdf")
            .response_content_disposition(content_disposition(name, download))
            .response_cache_control("private, no-store")
            .presigned(
                PresigningConfig::expires_in(LINK_LIFETIME).map_err(|error| laravel::Error::msg(error.to_string()))?,
            )
            .await
            .map_err(|error| laravel::Error::msg(format!("Couldn't sign a download link: {error}")))?;

        Ok(request.uri().to_string())
    }

    /// A link that uploads exactly `size_bytes` of `content_type` to `key`, valid for
    /// [`UPLOAD_LINK_LIFETIME`]. Both are signed, so storage refuses a file of any other size
    /// before it keeps a byte, whatever the browser says.
    pub async fn upload(&self, key: &str, content_type: &str, size_bytes: i64) -> laravel::Result<SignedUpload> {
        let Some((client, bucket)) = &self.s3 else {
            let upload = storage::temporary_upload_url(key, (UPLOAD_LINK_LIFETIME.as_secs() as i64).seconds()).await?;
            let mut headers: BTreeMap<String, String> = upload
                .headers
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_str().unwrap_or_default().to_string()))
                .collect();
            headers.insert("content-type".to_string(), content_type.to_string());
            return Ok(SignedUpload {
                url: upload.url,
                method: upload.method.to_string(),
                headers,
            });
        };

        let request = client
            .put_object()
            .bucket(bucket)
            .key(key)
            .content_type(content_type)
            .content_length(size_bytes)
            .presigned(
                PresigningConfig::expires_in(UPLOAD_LINK_LIFETIME)
                    .map_err(|error| laravel::Error::msg(error.to_string()))?,
            )
            .await
            .map_err(|error| laravel::Error::msg(format!("Couldn't sign an upload link: {error}")))?;

        Ok(SignedUpload {
            url: request.uri().to_string(),
            method: request.method().to_string(),
            headers: request
                .headers()
                .filter(|(name, _)| !name.eq_ignore_ascii_case("content-length") && !name.eq_ignore_ascii_case("host"))
                .map(|(name, value)| (name.to_lowercase(), value.to_string()))
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_given_exactly_with_an_ascii_fallback() {
        assert_eq!(
            content_disposition("Contract.pdf", true),
            "attachment; filename=\"Contract.pdf\"; filename*=UTF-8''Contract.pdf"
        );
        assert_eq!(
            content_disposition("Отчёт \"Q3\".pdf", false),
            "inline; filename=\"_____ _Q3_.pdf\"; filename*=UTF-8''%D0%9E%D1%82%D1%87%D1%91%D1%82%20%22Q3%22.pdf"
        );
    }

    #[tokio::test]
    async fn large_files_get_a_short_signed_link_with_our_headers() {
        let links = Links::new(&ObjectStorage {
            access_key_id: Some("AKIDEXAMPLE".to_string()),
            secret_access_key: Some("wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_string()),
            region: "us-east-1".to_string(),
            bucket: "paperless".to_string(),
            endpoint: Some("https://s3.paperless.test".to_string()),
            path_style: true,
        });

        let url = links
            .pdf("tenants/t/documents/d", "Big report.pdf", true)
            .await
            .unwrap();

        assert!(
            url.starts_with("https://s3.paperless.test/paperless/tenants/t/documents/d?"),
            "{url}"
        );
        assert!(url.contains("X-Amz-Expires=60"), "{url}");
        assert!(url.contains("response-content-type=application%2Fpdf"), "{url}");
        assert!(url.contains("response-content-disposition=attachment"), "{url}");
        assert!(url.contains("Big%2520report.pdf"), "{url}");
        assert!(url.contains("response-cache-control=private"), "{url}");
    }

    #[tokio::test]
    async fn upload_links_are_signed_for_one_size_and_type() {
        let links = Links::new(&ObjectStorage {
            access_key_id: Some("AKIDEXAMPLE".to_string()),
            secret_access_key: Some("wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_string()),
            region: "us-east-1".to_string(),
            bucket: "paperless".to_string(),
            endpoint: Some("https://s3.paperless.test".to_string()),
            path_style: true,
        });

        let upload = links
            .upload("tenants/t/documents/d", "application/pdf", 1234)
            .await
            .unwrap();

        assert_eq!(upload.method, "PUT");
        assert!(upload.url.contains("X-Amz-Expires=300"), "{}", upload.url);
        let signed = upload
            .url
            .split("X-Amz-SignedHeaders=")
            .nth(1)
            .unwrap()
            .split('&')
            .next()
            .unwrap();
        assert!(signed.contains("content-length"), "{signed}");
        assert!(signed.contains("content-type"), "{signed}");
        assert_eq!(
            upload.headers.get("content-type").map(String::as_str),
            Some("application/pdf")
        );
        assert!(!upload.headers.contains_key("content-length"));
    }
}
