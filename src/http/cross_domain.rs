//! Links between the platform domain and tenant domains, which share a scheme and port but not a
//! host.

/// `path` on `domain`, with the scheme and port of `current_url`.
pub fn url_on(current_url: &str, domain: &str, path: &str) -> String {
    let (scheme, rest) = current_url.split_once("://").unwrap_or(("https", current_url));
    let authority = rest.split('/').next().unwrap_or_default();
    let port = authority
        .rsplit_once(':')
        .map(|(_, port)| port)
        .filter(|port| port.parse::<u16>().is_ok());

    match port {
        Some(port) => format!("{scheme}://{domain}:{port}{path}"),
        None => format!("{scheme}://{domain}{path}"),
    }
}

#[cfg(test)]
mod tests {
    use super::url_on;

    #[test]
    fn keeps_the_scheme_and_port_but_swaps_the_host() {
        assert_eq!(
            url_on(
                "http://localhost:8000/platform/users",
                "acme.localhost",
                "/impersonation"
            ),
            "http://acme.localhost:8000/impersonation"
        );
        assert_eq!(
            url_on("https://paperless.example.com/platform", "acme.example.com", "/"),
            "https://acme.example.com/"
        );
    }
}
