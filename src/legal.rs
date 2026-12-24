//! The terms of service, privacy policy and data-processing agreement, as Markdown files in the
//! repository: `resources/legal/<kind>/<YYYY-MM-DD>.en.md`, with an optional Dhivehi translation
//! beside it (`<YYYY-MM-DD>.dv.md`). The date names the version and is the day it takes effect; the
//! latest that has is in force. English governs. A file may start with what changed since the
//! version before, which people read before agreeing again:
//!
//! ```markdown
//! ---
//! changes: Logs are kept for 90 days rather than 30.
//! ---
//! # Terms of service
//! ```
//!
//! Agreements record the SHA-256 of the English text, so a version in force that's edited is a
//! version nobody has agreed to yet: add a new file rather than changing one.

use laravel::Enum;
use laravel::container::singleton;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{LegalAcceptance, User};

/// Every file under `resources/legal/`, as `(kind, file name, text)`, compiled in by `build.rs`.
const FILES: &[(&str, &str, &str)] = include!(concat!(env!("OUT_DIR"), "/legal_documents.rs"));

/// Which legal document a version belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LegalDocumentKind {
    /// Agreed by everyone, when they join.
    Terms,
    /// Agreed by everyone, when they join.
    Privacy,
    /// Agreed for the organization by whoever registers it, as the controller of its data.
    DataProcessing,
}

impl LegalDocumentKind {
    pub const ALL: [Self; 3] = [Self::Terms, Self::Privacy, Self::DataProcessing];

    /// What everyone joining an organization agrees to.
    pub const FOR_MEMBERS: [Self; 2] = [Self::Terms, Self::Privacy];

    /// As it's written in URLs and folder names: `data-processing`.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Terms => "terms",
            Self::Privacy => "privacy",
            Self::DataProcessing => "data-processing",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.slug() == slug)
    }
}

/// One version of a legal document.
#[derive(Clone, Debug)]
pub struct LegalDocument {
    pub kind: LegalDocumentKind,
    /// The file's date, such as `2026-12-24`: the day it takes effect.
    pub version: String,
    pub effective_on: Date,
    /// In Markdown.
    pub body_en: String,
    pub body_dv: Option<String>,
    /// What changed since the version before.
    pub changes_en: Option<String>,
    pub changes_dv: Option<String>,
    /// Of `body_en`, which is what people agree to.
    pub sha256: String,
}

impl LegalDocument {
    /// A version from its files' text, front matter and all.
    pub fn new(kind: LegalDocumentKind, version: &str, english: &str, dhivehi: Option<&str>) -> Self {
        let effective_on: Date = version
            .parse()
            .unwrap_or_else(|_| panic!("resources/legal/{}/{version}: the name isn't a date", kind.slug()));
        let (changes_en, body_en) = front_matter(english);
        let dhivehi = dhivehi.map(front_matter);

        Self {
            kind,
            version: version.to_string(),
            effective_on,
            sha256: crate::digest::sha256(&body_en),
            body_en,
            changes_en,
            changes_dv: dhivehi.as_ref().and_then(|(changes, _)| changes.clone()),
            body_dv: dhivehi.map(|(_, body)| body),
        }
    }

    /// Its text in `language`, or the English that governs when there's no translation.
    pub fn body(&self, language: &str) -> &str {
        match (language, &self.body_dv) {
            ("dv", Some(body)) => body,
            _ => &self.body_en,
        }
    }

    /// What changed, in `language`, or in English when there's no translation.
    pub fn changes(&self, language: &str) -> Option<&str> {
        match (language, &self.changes_dv) {
            ("dv", Some(changes)) => Some(changes),
            _ => self.changes_en.as_deref(),
        }
    }
}

/// The `changes:` line of a file's front matter, if it has one, and the text after it.
fn front_matter(text: &str) -> (Option<String>, String) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return (None, text.trim().to_string());
    };
    let Some((header, body)) = rest.split_once("\n---\n") else {
        return (None, text.trim().to_string());
    };
    let changes = header
        .lines()
        .find_map(|line| line.strip_prefix("changes:"))
        .map(|changes| changes.trim().to_string())
        .filter(|changes| !changes.is_empty());

    (changes, body.trim().to_string())
}

/// Every version of every legal document. The application's comes from `resources/legal/`; tests
/// swap in their own.
#[derive(Clone, Debug, Default)]
pub struct LegalLibrary {
    /// By kind, oldest version first.
    documents: Vec<LegalDocument>,
}

impl LegalLibrary {
    pub fn new(mut documents: Vec<LegalDocument>) -> Self {
        documents.sort_by_key(|document| (kind_order(document.kind), document.effective_on));
        Self { documents }
    }

    /// The files compiled in from `resources/legal/`.
    pub fn from_files() -> Self {
        let mut documents = Vec::new();
        for (folder, name, text) in FILES {
            let Some(version) = name.strip_suffix(".en.md") else {
                assert!(
                    name.ends_with(".dv.md"),
                    "resources/legal/{folder}/{name}: legal documents are <YYYY-MM-DD>.en.md or .dv.md"
                );
                continue;
            };
            let kind = LegalDocumentKind::from_slug(folder)
                .unwrap_or_else(|| panic!("resources/legal/{folder}: not terms, privacy or data-processing"));
            let dhivehi = FILES
                .iter()
                .find(|(other, file, _)| other == folder && *file == format!("{version}.dv.md"))
                .map(|(_, _, text)| *text);
            documents.push(LegalDocument::new(kind, version, text, dhivehi));
        }
        Self::new(documents)
    }

    /// Every version, by kind and oldest first.
    pub fn all(&self) -> &[LegalDocument] {
        &self.documents
    }

    /// The version of each kind in force today, if there is one.
    pub fn in_force(&self) -> Vec<&LegalDocument> {
        LegalDocumentKind::ALL
            .into_iter()
            .filter_map(|kind| self.in_force_of(kind))
            .collect()
    }

    /// The version of `kind` in force today: the latest whose day has come, in UTC.
    pub fn in_force_of(&self, kind: LegalDocumentKind) -> Option<&LegalDocument> {
        let today = laravel::now().in_tz("UTC").ok()?.date();
        self.documents
            .iter()
            .rfind(|document| document.kind == kind && document.effective_on <= today)
    }

    /// The versions in force of `kinds`, as a form asks to agree to them.
    pub fn in_force_among(&self, kinds: &[LegalDocumentKind]) -> Vec<&LegalDocument> {
        self.in_force()
            .into_iter()
            .filter(|document| kinds.contains(&document.kind))
            .collect()
    }

    pub fn find(&self, kind: LegalDocumentKind, version: &str) -> Option<&LegalDocument> {
        self.documents
            .iter()
            .find(|document| document.kind == kind && document.version == version)
    }

    /// The versions in force that `user` has yet to agree to: the terms and the privacy policy,
    /// and the data-processing agreement once they've agreed to one for an organization.
    pub async fn awaiting(&self, user: &User) -> laravel::Result<Vec<&LegalDocument>> {
        let in_force = self.in_force();
        if in_force.is_empty() {
            return Ok(Vec::new());
        }
        let agreed = LegalAcceptance::query()
            .filter(LegalAcceptance::user_id.eq(user.id))
            .get()
            .await?;
        let agreed_to_a_dpa = agreed
            .iter()
            .any(|acceptance| acceptance.kind == LegalDocumentKind::DataProcessing);

        Ok(in_force
            .into_iter()
            .filter(|document| {
                (LegalDocumentKind::FOR_MEMBERS.contains(&document.kind) || agreed_to_a_dpa)
                    && !agreed.iter().any(|acceptance| acceptance.sha256 == document.sha256)
            })
            .collect())
    }
}

fn kind_order(kind: LegalDocumentKind) -> usize {
    LegalDocumentKind::ALL
        .iter()
        .position(|other| *other == kind)
        .unwrap_or_default()
}

#[singleton]
async fn legal_library() -> laravel::Result<LegalLibrary> {
    Ok(LegalLibrary::from_files())
}
