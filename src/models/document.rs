use laravel::Enum;
use laravel::auth::{Access, policy};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::model::{BelongsTo, Faker, HasMany, HasOne, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::document_workflow::signs_in_any;
use crate::models::permission::allow_with;
use crate::models::{DocumentWorkflow, Folder, PermissionName, Tenant, User};
use model_macros::{tenant_owned, versioned};
use serde::{Deserialize, Serialize};

/// What a stored file is for. Signatures live beside documents but never appear among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    Document,
    Signature,
    /// An organization's logo, uploaded through the app and complete as soon as it's created.
    Logo,
    /// The signed copy of an approved workflow's document, made by the app.
    Signed,
}

/// Where a file stands with the malware scanner. Only `Clean` and `NotScanned` files are ever
/// shown, downloaded or signed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScanStatus {
    /// Made by the app, or uploaded where no scanner is configured (development only).
    #[default]
    NotScanned,
    /// Passed the file checks and waits for the scanner; hidden until it answers.
    Pending,
    Clean,
    /// Malware was found: the file is in quarantine and the document deleted.
    Infected,
    /// The scanner couldn't give an answer after several tries; still hidden, and tried again
    /// later.
    Failed,
}

impl ScanStatus {
    /// Whether the file waits for a scan's answer: the first, or one tried again after failing.
    pub fn awaits_scan(self) -> bool {
        matches!(self, ScanStatus::Pending | ScanStatus::Failed)
    }

    /// Whether a file in this state may be used: shown, downloaded, put in a workflow or signed.
    pub fn is_usable(self) -> bool {
        matches!(self, ScanStatus::Clean | ScanStatus::NotScanned)
    }
}

#[tenant_owned]
#[versioned]
#[model(hooks)]
pub struct Document {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,

    pub created_by_user_id: Option<uuid::Uuid>,

    #[default]
    pub kind: DocumentKind,

    pub storage_key: String,
    pub original_filename: String,
    pub content_type: String,
    pub size_bytes: Option<i64>,
    pub sha256: Option<String>,

    pub upload_started: Timestamp,
    pub upload_ended: Option<Timestamp>,

    pub deactivated_at: Option<Timestamp>,
    pub deactivated_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    #[default]
    pub version: i64,

    /// How many times a check for a stalled upload looked in storage and found nothing.
    #[default]
    pub upload_check_attempts: i32,

    #[default]
    pub scan_status: ScanStatus,
    /// What the scanner found, such as `Win.Test.EICAR_HDB-1`, or why the scan failed.
    pub scan_result: Option<String>,
    pub scanned_at: Option<Timestamp>,
    pub quarantined_at: Option<Timestamp>,
    pub quarantine_deleted_at: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub created_by_user: BelongsTo<Option<User>>,

    #[has_many(foreign_key = "original_document_id")]
    pub workflows: HasMany<DocumentWorkflow>,
    #[has_one(foreign_key = "signed_document_id")]
    pub signed_workflow: HasOne<Option<DocumentWorkflow>>,
}

#[versioned]
impl Hooks for Document {}

impl Document {
    /// Where a file of the organization's is stored: `name` in its folder,
    /// `tenants/<tenant>/documents/`, which is what the webhook finishes uploads from.
    ///
    /// Keys are built from ids and fixed words only, never from anything a person typed, so
    /// `name` is refused unless it's lowercase letters, digits, `/`, `.`, `_` and `-`, with no
    /// empty, `.` or `..` part. The webhook matches keys exactly; keeping them this plain means no
    /// two can look alike or be read differently by storage.
    pub fn storage_key_for(tenant_id: uuid::Uuid, name: &str) -> laravel::Result<String> {
        let allowed = |character: char| matches!(character, 'a'..='z' | '0'..='9' | '/' | '.' | '_' | '-');
        let parts_are_plain = name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..");
        if !name.chars().all(allowed) || !parts_are_plain {
            return Err(laravel::Error::msg(format!(
                "Refusing an unsafe storage key name: {name:?}"
            )));
        }

        Ok(format!("{}{name}", Self::storage_folder(tenant_id)))
    }

    /// A new key beside the upload's own, for the copy that's checked and kept: no upload link was
    /// signed for it, so the file can't be replaced.
    pub fn checked_key(&self) -> laravel::Result<String> {
        self.ensure_stored_in_its_folder()?;
        let folder = Self::storage_folder(self.tenant_id);
        let name = self.storage_key.strip_prefix(&folder).unwrap_or_default();
        let (kind, file) = name.rsplit_once('/').map_or(("", name), |(kind, file)| (kind, file));
        let slash = if kind.is_empty() { "" } else { "/" };
        let extension = file
            .rsplit_once('.')
            .map_or(String::new(), |(_, extension)| format!(".{extension}"));

        Self::storage_key_for(
            self.tenant_id,
            &format!("{kind}{slash}{}{extension}", laravel::str::uuid()),
        )
    }

    /// Where an infected file is kept until it's deleted: `tenants/<tenant>/quarantine/` and the
    /// rest of its key, outside the organization's `documents/`, so the webhook never finishes it
    /// and nothing serves it.
    pub fn quarantine_key(&self) -> String {
        let tenant_prefix = Self::tenant_prefix(self.tenant_id);
        let rest = self
            .storage_key
            .strip_prefix(&tenant_prefix)
            .unwrap_or(&self.storage_key);

        format!("{tenant_prefix}quarantine/{rest}")
    }

    /// The organization's documents folder in storage.
    pub fn storage_folder(tenant_id: uuid::Uuid) -> String {
        format!("{}documents/", Self::tenant_prefix(tenant_id))
    }

    /// Everything of the organization's in storage is under this prefix, so its usage, export and
    /// deletion each read one place.
    pub fn tenant_prefix(tenant_id: uuid::Uuid) -> String {
        format!("tenants/{tenant_id}/")
    }

    /// Whether `key` is in an organization's documents folder, `tenants/<uuid>/documents/…`, as
    /// every stored document is. Quarantine and anything else under `tenants/` isn't.
    pub fn is_document_key(key: &str) -> bool {
        let Some((tenant, rest)) = key.strip_prefix("tenants/").and_then(|rest| rest.split_once('/')) else {
            return false;
        };

        uuid::Uuid::parse_str(tenant).is_ok_and(|id| id.hyphenated().to_string() == tenant)
            && rest.strip_prefix("documents/").is_some_and(|name| !name.is_empty())
    }

    /// Refuses a document whose file isn't in its organization's folder, so a wrong key can never
    /// hand one organization another's file.
    pub fn ensure_stored_in_its_folder(&self) -> laravel::Result<()> {
        if self.storage_key.starts_with(&Self::storage_folder(self.tenant_id)) {
            return Ok(());
        }

        Err(laravel::Error::msg(format!(
            "Document {} of organization {} is stored outside its organization's folder.",
            self.id, self.tenant_id
        )))
    }

    /// Renames the document unless someone else changed it since it was loaded.
    ///
    /// Returns `false` when the stored version no longer matches.
    /// Signatures are personal; routes for documents treat them as if they didn't exist.
    pub fn ensure_is_document(&self) -> laravel::Result<()> {
        laravel::abort_if(self.kind != DocumentKind::Document, StatusCode::NOT_FOUND)
    }

    /// Why `bytes` can't be taken as a document, if they can't. They must be a PDF that opens
    /// without a password and has a page, since that's what signing will need later.
    pub fn pdf_refusal(bytes: &[u8]) -> Option<&'static str> {
        // Readers accept the header anywhere in the first 1024 bytes.
        let head = &bytes[..bytes.len().min(1024)];
        if !head.windows(5).any(|window| window == b"%PDF-") {
            return Some("isn't a PDF");
        }

        match lopdf::Document::load_mem(bytes) {
            Err(_) => Some("is damaged and can't be opened"),
            // Opening without a password decrypts the file and drops `/Encrypt`; still there,
            // the file needs a password to open.
            Ok(pdf) if pdf.trailer.has(b"Encrypt") => Some("is password-protected"),
            Ok(pdf) if pdf.get_pages().is_empty() => Some("has no pages"),
            // Something it needs, such as a page, couldn't be read, and would be lost.
            Ok(pdf)
                if crate::active_content::has_unreadable_objects(&pdf)
                    || !crate::active_content::cleaning_keeps_pages(&pdf) =>
            {
                Some("is damaged and can't be opened")
            }
            Ok(_) => None,
        }
    }

    pub fn is_uploaded_by(&self, user_id: uuid::Uuid) -> bool {
        self.created_by_user_id == Some(user_id)
    }

    /// Whether the user uploaded the document, or started or signs in a workflow on it.
    pub async fn involves(&self, user_id: uuid::Uuid) -> laravel::Result<bool> {
        if self.is_uploaded_by(user_id) {
            return Ok(true);
        }

        let workflows = DocumentWorkflow::scoped(self.tenant_id)
            .filter(DocumentWorkflow::original_document_id.eq(self.id) & DocumentWorkflow::deleted_at.is_null())
            .get()
            .await?;

        if workflows.iter().any(|workflow| workflow.is_started_by(user_id)) {
            return Ok(true);
        }

        let workflow_ids: Vec<uuid::Uuid> = workflows.iter().map(|workflow| workflow.id).collect();

        signs_in_any(self.tenant_id, &workflow_ids, user_id).await
    }

    pub async fn rename(&self, original_filename: String) -> laravel::Result<bool> {
        Ok(self.versioned_update().original_filename(original_filename).await? > 0)
    }
}

pub struct DocumentPolicy;

#[policy]
impl DocumentPolicy {
    /// Seeing every document in the current tenant, not only one's own uploads.
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ViewAnyDocument,
            "documents.notAllowedToSeeEveryDocument",
        )
        .await
    }

    /// The uploader and anyone who started or signs in a workflow on the document may download
    /// it; so may anyone who can see a folder it's in, and anyone holding
    /// `documents.download_any` in the document's tenant.
    pub async fn download(user: &User, document: &Document) -> laravel::Result<Access> {
        if document.involves(user.id).await?
            || Folder::shares_document_with(document, user.id).await?
            || user
                .has_permission(document.tenant_id, PermissionName::DownloadAnyDocument)
                .await?
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(crate::tr!("documents.onlyInvolvedCanDownload")))
    }

    /// Who opened or downloaded the document and its signed copies: its uploader, and anyone who
    /// may see every document in its tenant.
    pub async fn view_downloads(user: &User, document: &Document) -> laravel::Result<Access> {
        if document.is_uploaded_by(user.id)
            || user
                .has_permission(document.tenant_id, PermissionName::ViewAnyDocument)
                .await?
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(crate::tr!("documents.onlyUploaderSeesDownloads")))
    }

    /// Only the uploader renames a document.
    pub fn rename(user: &User, document: &Document) -> Access {
        if document.is_uploaded_by(user.id) {
            Access::allow()
        } else {
            Access::deny(crate::tr!("documents.onlyUploaderCanRename"))
        }
    }

    /// The uploader may start a workflow on their own document; anyone holding
    /// `workflows.start` in the document's tenant may start one on any document there they may
    /// already download. Starting one makes them involved, so it must not be a way to see a
    /// document they couldn't otherwise.
    pub async fn start_workflow(user: &User, document: &Document) -> laravel::Result<Access> {
        if document.is_uploaded_by(user.id)
            || (user
                .has_permission(document.tenant_id, PermissionName::StartWorkflows)
                .await?
                && Self::download(user, document).await?.allowed())
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(crate::tr!("documents.onlyUploaderOrStarterCanStart")))
    }
}

#[factory(Document)]
pub struct DocumentFactory;

impl DocumentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Document> {
        create!(Document {
            tenant: Tenant::factory(),
            storage_key: format!("tenants/{}/documents/{}", fake.uuid(), fake.uuid()),
            original_filename: "document.pdf",
            content_type: "application/pdf",
            size_bytes: None::<i64>,
            sha256: None::<String>,
            upload_started: laravel::now(),
            upload_ended: Some(laravel::now()),
        })
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |document, fake| {
            document.tenant_id(tenant_id).storage_key(
                Document::storage_key_for(tenant_id, &fake.uuid().to_string()).expect("a uuid is a safe key name"),
            )
        })
    }

    pub fn uploaded_by(self, user_id: uuid::Uuid) -> Self {
        self.state(move |document, _| document.created_by_user_id(Some(user_id)))
    }

    pub fn incomplete(self) -> Self {
        self.state(|document, _| document.upload_ended(None::<Timestamp>))
    }
}
