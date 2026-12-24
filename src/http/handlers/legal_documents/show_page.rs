use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use laravel::prelude::Inject;
use laravel::routing::Params;
use route_macros::get;
use serde::Serialize;

use crate::http::middleware::ensure_legal_acceptance::ensure_legal_acceptance;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::legal::{LegalDocumentKind, LegalLibrary};

#[derive(Serialize, schemars::JsonSchema)]
pub struct LegalDocumentPageProps {
    pub kind: LegalDocumentKind,
    pub title: String,
    /// The version in force, or `None` before one takes effect.
    pub document: Option<PublishedVersion>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PublishedVersion {
    /// The day it took effect, which names it.
    pub version: String,
    /// In Markdown, in the reader's language when there's a translation.
    pub body: String,
    /// Whether `body` is the Dhivehi translation, the English text being the one that governs.
    pub translated: bool,
}

/// A legal document's version in force, for anyone to read, signed in or not.
#[get(
    path = "/legal/{kind}",
    group = Web,
    props = LegalDocumentPageProps,
    responses(StatusCode::NOT_FOUND),
    without_middleware(laravel::auth::Authenticate, ensure_two_factor, ensure_tenant_membership, ensure_legal_acceptance)
)]
pub async fn handler(library: Inject<LegalLibrary>, Params(kind): Params<String>) -> laravel::Result<Page> {
    let Some(kind) = LegalDocumentKind::from_slug(&kind) else {
        laravel::abort!(StatusCode::NOT_FOUND);
    };
    let language = crate::i18n::current();
    let document = library.in_force_of(kind).map(|document| PublishedVersion {
        version: document.version.clone(),
        body: document.body(language).to_string(),
        translated: language == "dv" && document.body_dv.is_some(),
    });

    Ok(inertia::render(
        "Legal/Show",
        LegalDocumentPageProps {
            kind,
            title: super::title(kind),
            document,
        },
    ))
}
