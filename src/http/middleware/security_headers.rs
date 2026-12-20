use laravel::http::{Next, Request, Response, middleware};
use laravel::view;

use crate::config::domains::Domains;
use crate::config::mailpit::Mailpit;
use crate::config::object_storage::ObjectStorage;
use crate::config::reverb_client::ReverbClient;
use crate::config::rustfs::RustFs;
use crate::config::security_headers::SecurityHeaders;

/// Adds the Content-Security-Policy and the other security headers to every web response; the
/// framework already sends `X-Frame-Options: SAMEORIGIN` and `X-Content-Type-Options: nosniff`.
///
/// Scripts run only with this request's nonce (`'strict-dynamic'` lets them load the chunks they
/// import), so the template's inline script carries `csp_nonce()`. Styles allow inline ones,
/// which Mantine sets as `style` attributes.
#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    let config = laravel::config();
    let mode = config.section::<SecurityHeaders>().csp_mode.trim().to_lowercase();
    let nonce = laravel::str::random(32);
    if mode != "off" {
        view::use_csp_nonce(&nonce);
    }

    let mut response = next.run(request).await;

    let policy = content_security_policy(
        &nonce,
        &Origins::from_config(),
        config.app.env.is_local(),
        !config.app.env.is_production(),
    );
    let csp_header = match mode.as_str() {
        "enforce" => Some("content-security-policy"),
        "off" => None,
        _ => Some("content-security-policy-report-only"),
    };
    if let Some(header) = csp_header {
        response = response.with_header(header, policy);
    }
    if config.app.env.is_production() {
        // Every organization is a subdomain of the platform's, all served over HTTPS.
        response = response.with_header("strict-transport-security", "max-age=31536000; includeSubDomains");
    }

    response
        .with_header("referrer-policy", "strict-origin-when-cross-origin")
        .with_header(
            "permissions-policy",
            "camera=(), microphone=(), geolocation=(), payment=(), usb=(), serial=(), bluetooth=()",
        )
        .with_header("cross-origin-opener-policy", "same-origin")
}

/// The other origins a page talks to.
pub struct Origins {
    /// Vite's dev server, while developing.
    pub vite: String,
    /// Reverb, for live updates, as `host:port`.
    pub reverb: String,
    /// The bucket, for uploads, large downloads and the saved signature.
    pub storage: Option<String>,
    /// Mailpit and the storage console, while developing: the sidebar asks each whether it's
    /// running before linking it.
    pub local_tools: Vec<String>,
}

impl Origins {
    fn from_config() -> Self {
        let config = laravel::config();
        let reverb = config.section::<ReverbClient>();
        let storage = config.section::<ObjectStorage>();
        Self {
            vite: format!("vite.{}", config.section::<Domains>().platform),
            reverb: format!("{}:{}", reverb.host, reverb.port),
            storage: storage.endpoint.as_deref().and_then(origin_of),
            local_tools: [
                &config.section::<Mailpit>().url,
                &config.section::<RustFs>().console_url,
            ]
            .into_iter()
            .filter_map(|url| origin_of(url))
            .collect(),
        }
    }
}

/// `scheme://host[:port]` of a URL.
fn origin_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next().filter(|host| !host.is_empty())?;
    Some(format!("{scheme}://{host}"))
}

/// The policy for one response. `local` adds Vite's dev server, which serves the modules and
/// hot reloading, and the local tools the sidebar checks; `api_docs` adds unpkg, where the API docs page (`/docs/api`, never in
/// production) loads Stoplight Elements' styles from.
pub fn content_security_policy(nonce: &str, origins: &Origins, local: bool, api_docs: bool) -> String {
    let storage = origins.storage.clone().unwrap_or_default();
    // Hot reloading talks to the dev server over a websocket; everything else loads over HTTPS.
    let (vite, vite_socket, tools) = if local {
        (
            format!("https://{}", origins.vite),
            format!("wss://{}", origins.vite),
            origins.local_tools.join(" "),
        )
    } else {
        (String::new(), String::new(), String::new())
    };
    let reverb = format!("wss://{0} https://{0}", origins.reverb);
    let fonts = "https://fonts.bunny.net";
    let docs = if api_docs { "https://unpkg.com" } else { "" };

    [
        // Firefox checks some of the dev server's module requests, such as an imported `.json`
        // file's (`?import`), against default-src rather than script-src.
        format!("default-src 'self' {vite}"),
        format!("script-src 'nonce-{nonce}' 'strict-dynamic' 'self' {vite}"),
        format!("style-src 'self' 'unsafe-inline' {fonts} {docs} {vite}"),
        format!("font-src 'self' data: {fonts} {docs} {vite}"),
        format!("img-src 'self' data: blob: {storage} {vite}"),
        format!("connect-src 'self' {reverb} {storage} {vite} {vite_socket} {tools}"),
        // pdf.js runs in a worker.
        format!("worker-src 'self' blob: {vite}"),
        "frame-src 'self'".to_string(),
        "frame-ancestors 'self'".to_string(),
        "object-src 'none'".to_string(),
        "base-uri 'self'".to_string(),
        "report-uri /api/csp-reports".to_string(),
    ]
    .into_iter()
    .map(|directive| directive.split_whitespace().collect::<Vec<_>>().join(" "))
    .collect::<Vec<_>>()
    .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origins() -> Origins {
        Origins {
            vite: "vite.paperless.test".to_string(),
            reverb: "ws.paperless.test:443".to_string(),
            storage: origin_of("https://s3.paperless.test/bucket"),
            local_tools: vec!["http://127.0.0.1:8025".to_string(), "http://127.0.0.1:9003".to_string()],
        }
    }

    #[test]
    fn the_policy_names_only_what_pages_load() {
        let policy = content_security_policy("abc", &origins(), false, false);

        assert!(
            policy.contains("script-src 'nonce-abc' 'strict-dynamic' 'self';"),
            "{policy}"
        );
        assert!(policy.contains("connect-src 'self' wss://ws.paperless.test:443 https://ws.paperless.test:443 https://s3.paperless.test;"), "{policy}");
        assert!(
            policy.contains("img-src 'self' data: blob: https://s3.paperless.test;"),
            "{policy}"
        );
        assert!(policy.starts_with("default-src 'self';"), "{policy}");
        assert!(policy.contains("object-src 'none'"));
        assert!(policy.contains("frame-ancestors 'self'"));
        assert!(!policy.contains("vite."), "no dev server outside development: {policy}");
        assert!(
            !policy.contains("127.0.0.1"),
            "no local tools outside development: {policy}"
        );
        assert!(!policy.contains("unpkg"), "no API docs in production: {policy}");
        assert!(!policy.contains("'unsafe-eval'"));
    }

    #[test]
    fn development_adds_vites_dev_server() {
        let policy = content_security_policy("abc", &origins(), true, true);

        assert!(
            policy.starts_with("default-src 'self' https://vite.paperless.test;"),
            "{policy}"
        );
        assert!(
            policy.contains("script-src 'nonce-abc' 'strict-dynamic' 'self' https://vite.paperless.test;"),
            "{policy}"
        );
        assert!(
            policy.contains("worker-src 'self' blob: https://vite.paperless.test"),
            "{policy}"
        );
        assert!(
            policy.contains(
                "https://vite.paperless.test wss://vite.paperless.test http://127.0.0.1:8025 http://127.0.0.1:9003;"
            ),
            "hot reloading, and the local tools the sidebar checks: {policy}"
        );
        assert_eq!(policy.matches("wss://vite.").count(), 1, "{policy}");
        assert!(
            policy.contains("style-src 'self' 'unsafe-inline' https://fonts.bunny.net https://unpkg.com"),
            "{policy}"
        );
    }
}
