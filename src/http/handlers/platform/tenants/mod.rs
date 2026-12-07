pub mod destroy_action;
pub mod index_page;
pub mod store_action;
pub mod update_action;

use laravel::validation::InvalidInput;

/// Hosts are matched against the request's host, so only a bare host name will ever match.
fn ensure_domain_is_a_host(domain: &str) -> laravel::Result<()> {
    let is_host = domain
        .split('.')
        .all(|label| !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));

    if !is_host {
        let mut errors = InvalidInput::new();
        errors.add("domain", "Enter a host name only, such as acme.example.com.");
        return Err(errors.into());
    }

    Ok(())
}
