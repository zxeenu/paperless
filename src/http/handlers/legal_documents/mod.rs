//! The terms of service, privacy policy and data-processing agreement, as anyone reads them.
pub mod show_page;

use serde::Serialize;

use crate::legal::{LegalDocument, LegalDocumentKind};

/// A version someone is asked to agree to, as a form lists it.
#[derive(Serialize, schemars::JsonSchema)]
pub struct LegalAgreement {
    pub kind: LegalDocumentKind,
    pub title: String,
    /// The day it takes effect, which names it: `2026-12-24`.
    pub version: String,
    /// What changed since the version before, if it says.
    pub changes: Option<String>,
    /// Its public page.
    pub href: String,
    /// Of its English text: what agreeing to it sends back.
    pub sha256: String,
}

impl LegalAgreement {
    pub fn of(document: &&LegalDocument) -> Self {
        Self {
            kind: document.kind,
            title: title(document.kind),
            version: document.version.clone(),
            changes: document.changes(crate::i18n::current()).map(str::to_string),
            href: show_page::path(document.kind.slug()),
            sha256: document.sha256.clone(),
        }
    }
}

pub fn title(kind: LegalDocumentKind) -> String {
    match kind {
        LegalDocumentKind::Terms => crate::tr!("legal.terms"),
        LegalDocumentKind::Privacy => crate::tr!("legal.privacy"),
        LegalDocumentKind::DataProcessing => crate::tr!("legal.dataProcessing"),
    }
}
