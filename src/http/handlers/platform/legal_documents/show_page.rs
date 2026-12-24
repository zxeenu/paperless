use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::{Query, StatusCode};
use laravel::inertia::{self, Page};
use laravel::prelude::Inject;
use laravel::routing::Params;
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::legal_documents::title;
use crate::http::handlers::platform::TenantOption;
use crate::legal::{LegalDocumentKind, LegalLibrary};
use crate::models::{LegalAcceptance, Tenant, User};

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct LegalAcceptancesQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformLegalDocumentPageProps {
    pub title: String,
    pub document: PlatformLegalDocument,
    /// Who agreed to it, newest first.
    pub acceptances: Vec<LegalAcceptanceItem>,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformLegalDocument {
    pub kind: LegalDocumentKind,
    /// The day it takes effect, which names its file.
    pub version: String,
    /// Where it's written, in the repository.
    pub file: String,
    /// This page.
    pub href: String,
    pub sha256: String,
    pub body_en: String,
    pub body_dv: Option<String>,
    pub changes_en: Option<String>,
    pub changes_dv: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct LegalAcceptanceItem {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    /// As they were called when they agreed.
    pub name: String,
    pub email: String,
    /// The organization they were joining or using; `None` if it's gone or there was none.
    pub tenant: Option<TenantOption>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub accepted_at: String,
}

/// One version of a legal document, and everyone who agreed to it, with when and from where.
#[get(
    path = "/platform/legal/{kind}/{version}",
    group = Platform,
    props = PlatformLegalDocumentPageProps,
    query = LegalAcceptancesQuery,
    responses(StatusCode::OK, StatusCode::NOT_FOUND)
)]
pub async fn handler(
    _admin: Authenticated<User>,
    library: Inject<LegalLibrary>,
    Params((kind, version)): Params<(String, String)>,
    Query(_page): Query<LegalAcceptancesQuery>,
) -> laravel::Result<Page> {
    let Some(document) = LegalDocumentKind::from_slug(&kind).and_then(|kind| library.find(kind, &version)) else {
        laravel::abort!(StatusCode::NOT_FOUND);
    };
    let paginator = LegalAcceptance::query()
        .filter(LegalAcceptance::sha256.eq(&document.sha256))
        .order_by(LegalAcceptance::created_at.desc())
        .order_by(LegalAcceptance::id.desc())
        .paginate(50)
        .await?;

    let current_page = paginator.current_page();
    let last_page = paginator.last_page();
    let per_page = paginator.per_page();
    let total = paginator.total();
    let acceptances = paginator.into_items();
    let tenant_ids: Vec<uuid::Uuid> = acceptances
        .iter()
        .filter_map(|acceptance| acceptance.tenant_id)
        .collect();
    // Across organizations: platform admins see agreements made in every one.
    let tenants: HashMap<uuid::Uuid, Tenant> = Tenant::query()
        .filter(Tenant::id.is_in(&tenant_ids))
        .get()
        .await?
        .into_iter()
        .map(|tenant| (tenant.id, tenant))
        .collect();

    Ok(inertia::render(
        "Platform/Legal/Show",
        PlatformLegalDocumentPageProps {
            title: format!("{} · {}", title(document.kind), document.version),
            acceptances: acceptances
                .iter()
                .map(|acceptance| LegalAcceptanceItem {
                    id: acceptance.id,
                    user_id: acceptance.user_id,
                    name: acceptance.user_name.clone(),
                    email: acceptance.user_email.clone(),
                    tenant: acceptance
                        .tenant_id
                        .and_then(|id| tenants.get(&id))
                        .map(TenantOption::from),
                    ip_address: acceptance.ip_address.clone(),
                    user_agent: acceptance.user_agent.clone(),
                    accepted_at: acceptance.created_at.to_string(),
                })
                .collect(),
            document: PlatformLegalDocument {
                kind: document.kind,
                version: document.version.clone(),
                file: format!("resources/legal/{}/{}.en.md", document.kind.slug(), document.version),
                href: path(document.kind.slug(), &document.version),
                sha256: document.sha256.clone(),
                body_en: document.body_en.clone(),
                body_dv: document.body_dv.clone(),
                changes_en: document.changes_en.clone(),
                changes_dv: document.changes_dv.clone(),
            },
            current_page,
            last_page,
            per_page,
            total,
        },
    ))
}
