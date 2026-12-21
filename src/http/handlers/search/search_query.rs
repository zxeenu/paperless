use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::middleware::Throttle;
use laravel::http::{Json, Query};
use laravel_openapi::schemars;
use route_macros::get;
use serde::Serialize;

use crate::models::{
    Document, DocumentKind, DocumentPolicy, DocumentWorkflow, DocumentWorkflowLevel, DocumentWorkflowParticipant,
    DocumentWorkflowPolicy, Folder, FolderDocument, TenantUser, User, WorkflowStatus,
};
use crate::tenancy::CurrentTenant;

/// Candidates read per way of matching, before checking who may see them.
const CANDIDATES: u64 = 25;
/// Results shown per kind.
const SHOWN: usize = 8;
/// People an email search follows.
const PEOPLE: u64 = 5;

#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct SearchQuery {
    /// A document's or workflow's ID, an email address (or part of one), or part of a name.
    #[default]
    #[validate(max_length(200))]
    pub q: String,
}

#[derive(Serialize, schemars::JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchKind {
    Document,
    Workflow,
    Folder,
}

/// How a result is related to what was searched for.
#[derive(Serialize, schemars::JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchRelation {
    /// Its own ID.
    Id,
    /// Its own name.
    Name,
    /// A workflow on a document that matched.
    Document,
    /// A folder holding a document that matched.
    Folder,
    /// A workflow the matching person signs in.
    Signatory,
    /// A workflow the matching person started.
    StartedBy,
    /// A document the matching person uploaded.
    UploadedBy,
    /// A folder the matching person owns.
    Owner,
}

#[derive(Serialize, schemars::JsonSchema, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub relation: SearchRelation,
    /// What it matched through: the person's name, or the document's filename.
    pub detail: Option<String>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SearchResult {
    pub kind: SearchKind,
    pub id: uuid::Uuid,
    pub title: String,
    /// A workflow's document.
    pub subtitle: Option<String>,
    /// A workflow's status.
    pub status: Option<WorkflowStatus>,
    pub matches: Vec<SearchMatch>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SearchResponse {
    /// Documents, then workflows, then folders, each once, with every way it matched.
    pub results: Vec<SearchResult>,
}

/// What matched, in the order found, with each way it matched once.
#[derive(Default)]
struct Found {
    order: Vec<uuid::Uuid>,
    matches: HashMap<uuid::Uuid, Vec<SearchMatch>>,
}

impl Found {
    fn add(&mut self, id: uuid::Uuid, relation: SearchRelation, detail: Option<&str>) {
        let found = self.matches.entry(id).or_insert_with(|| {
            self.order.push(id);
            Vec::new()
        });
        let found_match = SearchMatch {
            relation,
            detail: detail.map(str::to_string),
        };
        if !found.contains(&found_match) {
            found.push(found_match);
        }
    }

    fn take(&mut self, id: uuid::Uuid) -> Vec<SearchMatch> {
        self.matches.remove(&id).unwrap_or_default()
    }
}

/// Finds the documents, workflows and folders the user may open by a document's or workflow's
/// ID, a member's email address, or the words of a name in any order, saying how each is related to what was searched for.
#[get(
    path = "/search",
    group = Web,
    query = SearchQuery,
    responses(StatusCode::OK),
    middleware(Throttle::per_minute(120))
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    Query(params): Query<SearchQuery>,
) -> laravel::Result<Json<SearchResponse>> {
    let q = params.q.trim();
    if q.chars().count() < 2 {
        return Ok(Json(SearchResponse { results: Vec::new() }));
    }
    let id: Vec<uuid::Uuid> = uuid::Uuid::parse_str(q).into_iter().collect();
    let words: Vec<&str> = q.split_whitespace().collect();

    let (mut documents, mut workflows, mut folders) = (Found::default(), Found::default(), Found::default());

    let named_documents = Document::scoped(tenant.id)
        .filter(
            Document::kind.eq(DocumentKind::Document)
                & Document::deactivated_at.is_null()
                & Document::deleted_at.is_null()
                & (Document::id.is_in(&id) | every_word(&words, |word| Document::original_filename.contains(word))),
        )
        .order_by(Document::upload_started.desc())
        .limit(CANDIDATES)
        .get()
        .await?;
    for document in &named_documents {
        let relation = if id.contains(&document.id) {
            SearchRelation::Id
        } else {
            SearchRelation::Name
        };
        documents.add(document.id, relation, None);
    }

    // A matching document brings its workflows and the folders it's filed in.
    let filenames: HashMap<uuid::Uuid, &str> = named_documents
        .iter()
        .map(|document| (document.id, document.original_filename.as_str()))
        .collect();
    let document_ids: Vec<uuid::Uuid> = filenames.keys().copied().collect();
    for workflow in DocumentWorkflow::scoped(tenant.id)
        .filter(DocumentWorkflow::original_document_id.is_in(&document_ids) & DocumentWorkflow::deleted_at.is_null())
        .order_by(DocumentWorkflow::created_at.desc())
        .limit(CANDIDATES)
        .get()
        .await?
    {
        workflows.add(
            workflow.id,
            SearchRelation::Document,
            filenames.get(&workflow.original_document_id).copied(),
        );
    }
    let visible_folders = Folder::scoped(tenant.id)
        .filter(Folder::visible_to(tenant.id, user.id))
        .pluck(Folder::id)
        .await?;
    for filing in FolderDocument::scoped(tenant.id)
        .filter(
            FolderDocument::document_id.is_in(&document_ids)
                & FolderDocument::folder_id.is_in(&visible_folders)
                & FolderDocument::deleted_at.is_null(),
        )
        .limit(CANDIDATES)
        .get()
        .await?
    {
        folders.add(
            filing.folder_id,
            SearchRelation::Folder,
            filenames.get(&filing.document_id).copied(),
        );
    }

    for workflow in DocumentWorkflow::scoped(tenant.id)
        .filter(
            DocumentWorkflow::deleted_at.is_null()
                & (DocumentWorkflow::id.is_in(&id) | every_word(&words, |word| DocumentWorkflow::name.contains(word))),
        )
        .order_by(DocumentWorkflow::created_at.desc())
        .limit(CANDIDATES)
        .get()
        .await?
    {
        let relation = if id.contains(&workflow.id) {
            SearchRelation::Id
        } else {
            SearchRelation::Name
        };
        workflows.add(workflow.id, relation, None);
    }

    for folder in Folder::scoped(tenant.id)
        .filter(Folder::id.is_in(&visible_folders) & every_word(&words, |word| Folder::name.contains(word)))
        .order_by(Folder::name.asc())
        .limit(CANDIDATES)
        .get()
        .await?
    {
        folders.add(folder.id, SearchRelation::Name, None);
    }

    if id.is_empty() {
        let members = TenantUser::query()
            .filter(TenantUser::tenant_id.eq(tenant.id))
            .pluck(TenantUser::user_id)
            .await?;
        let people = User::query()
            .filter(User::id.is_in(&members) & User::email.contains(q))
            .order_by(User::email.asc())
            .limit(PEOPLE)
            .get()
            .await?;
        for person in &people {
            add_persons(
                tenant.id,
                person,
                &visible_folders,
                &mut documents,
                &mut workflows,
                &mut folders,
            )
            .await?;
        }
    }

    let mut results = Vec::new();

    let mut shown = 0;
    for document in Document::scoped(tenant.id)
        .filter(Document::id.is_in(&documents.order))
        .get()
        .await?
        .into_iter()
        .map(|document| (documents.order.iter().position(|id| *id == document.id), document))
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_values()
    {
        if shown == SHOWN || !user.can(DocumentPolicy::download, &document).await? {
            continue;
        }
        shown += 1;
        results.push(SearchResult {
            kind: SearchKind::Document,
            id: document.id,
            matches: documents.take(document.id),
            title: document.original_filename,
            subtitle: None,
            status: None,
        });
    }

    let mut shown = 0;
    for workflow in DocumentWorkflow::scoped(tenant.id)
        .filter(DocumentWorkflow::id.is_in(&workflows.order))
        .with(DocumentWorkflow::original_document)
        .get()
        .await?
        .into_iter()
        .map(|workflow| (workflows.order.iter().position(|id| *id == workflow.id), workflow))
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_values()
    {
        if shown == SHOWN || !user.can(DocumentWorkflowPolicy::view, &workflow).await? {
            continue;
        }
        shown += 1;
        results.push(SearchResult {
            kind: SearchKind::Workflow,
            id: workflow.id,
            matches: workflows.take(workflow.id),
            subtitle: Some(workflow.original_document.original_filename.clone()),
            status: Some(workflow.status),
            title: workflow.name,
        });
    }

    for folder in Folder::scoped(tenant.id)
        .filter(Folder::id.is_in(&folders.order))
        .get()
        .await?
        .into_iter()
        .map(|folder| (folders.order.iter().position(|id| *id == folder.id), folder))
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_values()
        .take(SHOWN)
    {
        results.push(SearchResult {
            kind: SearchKind::Folder,
            id: folder.id,
            matches: folders.take(folder.id),
            title: folder.name,
            subtitle: None,
            status: None,
        });
    }

    Ok(Json(SearchResponse { results }))
}

/// Names holding every word searched for, in any order and anywhere in the name, so "study optical"
/// finds "Optical Fibers Study.pdf".
fn every_word<C: std::ops::BitAnd<Output = C>>(words: &[&str], contains: impl Fn(&str) -> C) -> C {
    words
        .iter()
        .map(|word| contains(word))
        .reduce(|all, next| all & next)
        .expect("a search of two or more characters has a word")
}

/// What a member whose email matched is related to: workflows they sign in or started,
/// documents they uploaded, and folders they own.
async fn add_persons(
    tenant_id: uuid::Uuid,
    person: &User,
    visible_folders: &[uuid::Uuid],
    documents: &mut Found,
    workflows: &mut Found,
    folders: &mut Found,
) -> laravel::Result<()> {
    let name = Some(person.name.as_str());

    let levels = DocumentWorkflowParticipant::scoped(tenant_id)
        .filter(DocumentWorkflowParticipant::user_id.eq(person.id) & DocumentWorkflowParticipant::deleted_at.is_null())
        .pluck(DocumentWorkflowParticipant::document_workflow_level_id)
        .await?;
    let signs_in = DocumentWorkflowLevel::scoped(tenant_id)
        .filter(DocumentWorkflowLevel::id.is_in(&levels) & DocumentWorkflowLevel::deleted_at.is_null())
        .pluck(DocumentWorkflowLevel::document_workflow_id)
        .await?;
    for workflow in DocumentWorkflow::scoped(tenant_id)
        .filter(
            DocumentWorkflow::deleted_at.is_null()
                & (DocumentWorkflow::id.is_in(&signs_in) | DocumentWorkflow::created_by_user_id.eq(person.id)),
        )
        .order_by(DocumentWorkflow::created_at.desc())
        .limit(CANDIDATES)
        .get()
        .await?
    {
        if signs_in.contains(&workflow.id) {
            workflows.add(workflow.id, SearchRelation::Signatory, name);
        }
        if workflow.created_by_user_id == person.id {
            workflows.add(workflow.id, SearchRelation::StartedBy, name);
        }
    }

    for document in Document::scoped(tenant_id)
        .filter(
            Document::created_by_user_id.eq(Some(person.id))
                & Document::kind.eq(DocumentKind::Document)
                & Document::deactivated_at.is_null()
                & Document::deleted_at.is_null(),
        )
        .order_by(Document::upload_started.desc())
        .limit(CANDIDATES)
        .get()
        .await?
    {
        documents.add(document.id, SearchRelation::UploadedBy, name);
    }

    for folder in Folder::scoped(tenant_id)
        .filter(Folder::id.is_in(visible_folders) & Folder::owner_user_id.eq(person.id))
        .limit(CANDIDATES)
        .pluck(Folder::id)
        .await?
    {
        folders.add(folder, SearchRelation::Owner, name);
    }

    Ok(())
}
