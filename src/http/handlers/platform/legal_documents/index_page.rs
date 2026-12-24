use laravel::auth::Authenticated;
use laravel::inertia::{self, Page};
use laravel::prelude::Inject;
use route_macros::get;
use serde::Serialize;

use super::show_page;
use crate::http::handlers::legal_documents::title;
use crate::legal::{LegalDocumentKind, LegalLibrary};
use crate::models::{LegalAcceptance, User};

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformLegalDocumentsPageProps {
    pub title: String,
    /// Every version, by document, newest first.
    pub documents: Vec<PlatformLegalDocumentItem>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformLegalDocumentItem {
    pub kind: LegalDocumentKind,
    pub title: String,
    /// The day it takes effect, which names its file.
    pub version: String,
    /// The version people are asked to agree to now.
    pub in_force: bool,
    /// Its day is still to come.
    pub upcoming: bool,
    pub has_translation: bool,
    pub acceptances: u64,
    pub href: String,
}

/// Every version of the terms of service, privacy policy and data-processing agreement in
/// `resources/legal/`, with which is in force and how many have agreed to each.
#[get(path = "/platform/legal", group = Platform, props = PlatformLegalDocumentsPageProps)]
pub async fn handler(_admin: Authenticated<User>, library: Inject<LegalLibrary>) -> laravel::Result<Page> {
    let in_force: Vec<&str> = library
        .in_force()
        .iter()
        .map(|document| document.sha256.as_str())
        .collect();
    let today = laravel::now().in_tz("UTC")?.date();

    let mut documents = Vec::new();
    for document in library.all().iter().rev() {
        documents.push(PlatformLegalDocumentItem {
            kind: document.kind,
            title: title(document.kind),
            version: document.version.clone(),
            in_force: in_force.contains(&document.sha256.as_str()),
            upcoming: document.effective_on > today,
            has_translation: document.body_dv.is_some(),
            acceptances: LegalAcceptance::query()
                .filter(LegalAcceptance::sha256.eq(&document.sha256))
                .count()
                .await?,
            href: show_page::path(document.kind.slug(), &document.version),
        });
    }
    documents.sort_by_key(|item| LegalDocumentKind::ALL.iter().position(|kind| *kind == item.kind));

    Ok(inertia::render(
        "Platform/Legal/Index",
        PlatformLegalDocumentsPageProps {
            title: "Legal documents".to_string(),
            documents,
        },
    ))
}
