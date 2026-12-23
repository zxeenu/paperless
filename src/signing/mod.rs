//! The signed copy of an approved workflow's document: the original with every signatory's
//! recorded signature drawn into their boxes, then audit-trail pages recording how it was approved.
//! The original is never changed; the copy is its own `signed` document, kept with its SHA-256 on
//! the workflow.
//!
//! The job carries only the workflow's id, so the workflow and everything loaded from it are read
//! unscoped, then checked to be the workflow's organization's ([`owned_by`]): a row of another
//! organization stops the signed copy.

pub mod audit_trail;
pub mod fonts;
pub mod stamp;
pub mod typeset;
pub mod wording;

use std::collections::{HashMap, HashSet};

use laravel::db::{self, sqlx::types::uuid};
use laravel::http::StatusCode;
use laravel::model::create;
use laravel::storage;
use laravel::str;
use laravel::time::Timestamp;

use crate::active_content;
use crate::digest;
use crate::features;
use crate::http::cross_domain::url_on;
use crate::http::handlers::verifications;
use crate::http::handlers::workflows::approvals_page;
use crate::models::{
    Document, DocumentKind, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField,
    DocumentWorkflowFieldValue, DocumentWorkflowLevel, DocumentWorkflowParticipant, DocumentWorkflowSigningAttempt,
    IdentityConfirmation, Language, LanguageDirection, NotificationType, ParticipantStatus, SigningSource, Tenant,
    TenantOwned, User, WorkflowAction, WorkflowFieldType,
};
use crate::notifications::{Notification, notify};
use crate::ops;
use crate::sandbox::Inspector;
use crate::seal::{self, Signer, Slot};
use crate::telegram::escape;
use audit_trail::{Entry, Section, Trail};
use laravel::feature::HasFeatures as _;
use stamp::{Stamp, StampContent};
use wording::Wording;

/// `records`, once every one is certain to be the workflow's organization's. Filtering by
/// organization instead would quietly leave a mismatched signatory out of the copy; refusing
/// stops the copy, keeps the failed try and alerts ops.
fn owned_by<T: TenantOwned>(records: Vec<T>, tenant_id: uuid::Uuid) -> laravel::Result<Vec<T>> {
    for record in &records {
        record.ensure_belongs_to(tenant_id)?;
    }

    Ok(records)
}

/// What started a try at the signed copy, for its [`DocumentWorkflowSigningAttempt`].
#[derive(Clone, Copy, Debug)]
pub struct Trigger {
    pub source: SigningSource,
    /// Which of the queue's tries; 1 for a retry.
    pub attempt: u32,
    /// Whether the queue tries again if this one fails.
    pub will_retry: bool,
    pub requested_by: Option<uuid::Uuid>,
}

impl Trigger {
    pub fn retry_by(user_id: uuid::Uuid) -> Self {
        Trigger {
            source: SigningSource::Retry,
            attempt: 1,
            will_retry: false,
            requested_by: Some(user_id),
        }
    }
}

/// [`sign`], keeping a [`DocumentWorkflowSigningAttempt`] of how it went. A failure nothing will
/// try again is [given up](give_up) on.
pub async fn attempt(workflow_id: uuid::Uuid, trigger: Trigger) -> laravel::Result<()> {
    // Boxed: its state is large enough to overflow the stack of a retry under the web middleware.
    let outcome = Box::pin(sign(workflow_id)).await;
    let (succeeded, error) = match &outcome {
        Ok(false) => return Ok(()),
        Ok(true) => (true, None),
        Err(error) => (false, Some(reason(error))),
    };

    if DocumentWorkflow::unscoped().find(workflow_id).await?.is_some() {
        create!(DocumentWorkflowSigningAttempt {
            document_workflow_id: workflow_id,
            source: trigger.source,
            attempt: trigger.attempt as i32,
            requested_by_user_id: trigger.requested_by,
            succeeded: succeeded,
            error: error,
            will_retry: !succeeded && trigger.will_retry,
        })
        .await?;
    }

    match outcome {
        Err(error) if !trigger.will_retry => {
            give_up(workflow_id, &error).await?;
            Err(error)
        }
        outcome => outcome.map(|_| ()),
    }
}

/// The audit-trail pages after the document, made one of two ways. Organizations get the
/// typeset ones with the `typst_audit_trail` flag; the drawn ones stay for switching back.
#[derive(serde::Serialize, serde::Deserialize)]
pub enum TrailPages {
    /// Drawn with lopdf ([`audit_trail::append`]), in English.
    Drawn(Trail),
    /// Typeset with Typst ([`typeset::append`]): one trail per language, each complete on its
    /// own, one after the other.
    Typeset(Vec<Trail>),
}

/// The signed copy itself: `pdf` with each stamp drawn on its page, showing `images` by index,
/// and the trail's pages after it, with no active content, and room for its seal if it gets one.
/// Parses `pdf` and the images, so it runs in the sandbox (see
/// [`Inspector::sign`]), never on its own in the worker.
pub fn render(
    pdf: &[u8],
    images: &[Vec<u8>],
    stamps: &[Stamp],
    trail: &TrailPages,
    slot: Option<&Slot>,
) -> laravel::Result<Vec<u8>> {
    let mut document = lopdf::Document::load_mem(pdf)?;
    if document.is_encrypted() {
        return Err(laravel::Error::msg("Encrypted PDFs can't be signed."));
    }
    // Uploads are cleaned when they arrive; again here, for anything stored before that.
    active_content::strip(&mut document);

    stamp::stamp(&mut document, stamps, images)?;
    match trail {
        TrailPages::Drawn(trail) => audit_trail::append(&mut document, trail)?,
        TrailPages::Typeset(trails) => {
            let page_count = document.get_pages().len();
            for trail in trails {
                typeset::append(&mut document, trail, page_count)?;
            }
        }
    }
    if let Some(slot) = slot {
        seal::add_slot(&mut document, slot)?;
    }
    active_content::ensure_none(&document)?;

    let mut signed = Vec::new();
    document.save_to(&mut signed)?;
    Ok(signed)
}

/// Renders the signed copy in the sandbox, where the PDF and the images are parsed, then seals it
/// here, if it's to be sealed, and says who the seal names.
pub async fn make_copy(
    pdf: &[u8],
    images: &[Vec<u8>],
    stamps: &[Stamp],
    trail: &TrailPages,
) -> laravel::Result<(Vec<u8>, Option<Signer>)> {
    let sandbox = laravel::resolve::<Inspector>().await?;
    let Some(provider) = seal::provider()? else {
        return Ok((sandbox.sign(pdf, images, stamps, trail, None).await?, None));
    };

    let signer = Signer::of(provider.as_ref())?;
    signer.ensure_valid()?;
    let slot = Slot::new(&signer.name, &Timestamp::now());
    let copy = sandbox.sign(pdf, images, stamps, trail, Some(&slot)).await?;

    Ok((seal::fill(copy, &slot, provider.as_ref()).await?, Some(signer)))
}

/// Makes the signed copy of an approved workflow's document, once, and says whether it did.
/// Anything else is left alone.
pub async fn sign(workflow_id: uuid::Uuid) -> laravel::Result<bool> {
    let Some(workflow) = DocumentWorkflow::unscoped().find(workflow_id).await? else {
        return Ok(false);
    };
    if !workflow.allows(WorkflowAction::MakeSignedCopy)
        || workflow.signed_document_id.is_some()
        || workflow.deleted_at.is_some()
    {
        return Ok(false);
    }

    let original = Document::unscoped().find_or_fail(workflow.original_document_id).await?;
    original.ensure_belongs_to(workflow.tenant_id)?;
    original.ensure_stored_in_its_folder()?;
    if !original.scan_status.is_usable() {
        return Err(laravel::Error::msg(format!(
            "The document for workflow {} hasn't passed its malware scan ({:?}).",
            workflow.id, original.scan_status
        )));
    }
    let pdf = storage::get(&original.storage_key).await?;
    let expected = workflow.original_document_sha256.as_ref().or(original.sha256.as_ref());
    if expected.is_some_and(|expected| *expected != digest::sha256(&pdf)) {
        return Err(laravel::Error::msg(format!(
            "The document for workflow {} no longer matches the one that was signed.",
            workflow.id
        )));
    }

    let signatures = recorded_signatures(&workflow).await?;
    let tenant = Tenant::find_or_fail(workflow.tenant_id).await?;
    let clock = &Clock::of(&tenant);
    let stamps: Vec<Stamp> = signatures
        .iter()
        .enumerate()
        .flat_map(|(index, signed)| {
            signed
                .fields
                .iter()
                .filter_map(move |field| stamp_for(field, index, signed, clock))
        })
        .collect();
    let images: Vec<Vec<u8>> = signatures.into_iter().map(|signed| signed.image).collect();
    let trail = trail_pages(&workflow, &tenant, &original, expected).await?;

    let (signed_pdf, signer) = make_copy(&pdf, &images, &stamps, &trail).await?;
    let signed_sha256 = digest::sha256(&signed_pdf);
    let size_bytes = signed_pdf.len() as i64;
    let key = Document::storage_key_for(workflow.tenant_id, &format!("signed/{}.pdf", str::uuid()))?;
    storage::put(&key, signed_pdf).await?;

    let stored = db::transaction(async |_| {
        let workflow = DocumentWorkflow::scoped(workflow.tenant_id)
            .lock_for_update()
            .find_or_fail(workflow.id)
            .await?;
        // Made meanwhile by another attempt: theirs stands.
        if workflow.signed_document_id.is_some() {
            return Ok(false);
        }

        let signed = create!(Document {
            tenant_id: workflow.tenant_id,
            kind: DocumentKind::Signed,
            created_by_user_id: None::<uuid::Uuid>,
            storage_key: key.clone(),
            original_filename: signed_filename(&original.original_filename),
            content_type: "application/pdf",
            size_bytes: Some(size_bytes),
            sha256: Some(signed_sha256.clone()),
            upload_started: Timestamp::now(),
            upload_ended: Some(Timestamp::now()),
        })
        .await?;

        let updated = workflow
            .versioned_update()
            .signed_document_id(Some(signed.id))
            .signed_document_sha256(Some(signed_sha256.clone()))
            .await?;
        laravel::abort_if(updated == 0, StatusCode::CONFLICT)?;

        DocumentWorkflowAuditLog::record_by_system(
            &workflow,
            CREATED_ACTION,
            Some(("document", signed.id)),
            match &signer {
                None => serde_json::json!({ "sha256": signed_sha256 }),
                Some(signer) => serde_json::json!({
                    "sha256": signed_sha256,
                    "seal": { "signer": signer.name, "certificate_sha256": signer.fingerprint },
                }),
            },
        )
        .await?;

        notify(
            workflow.tenant_id,
            &[workflow.created_by_user_id],
            Notification {
                r#type: NotificationType::SignedCopyReady,
                title: crate::text!("notifications.signedCopyReady2"),
                body: crate::text!("notifications.theSignedCopyOf", workflow = workflow.name),
                path: Some(approvals_page::path(&workflow)),
            },
        )
        .await?;

        Ok(true)
    })
    .await;

    // Another attempt's copy stands, or nothing was recorded: either way this file is unused.
    match stored {
        Ok(true) => Ok(true),
        Ok(false) => storage::delete(&key).await.map(|()| false),
        Err(error) => {
            if let Err(cleanup) = storage::delete(&key).await {
                tracing::warn!("Couldn't remove the unused signed copy {key}: {cleanup}");
            }
            Err(error)
        }
    }
}

/// Making the signed copy failed and nothing will try again: the workflow's history says so,
/// with the error in its metadata, and the ops group hears which workflow it was. The latest
/// try stops counting as one the queue will repeat. Nothing changes once a copy exists.
pub async fn give_up(workflow_id: uuid::Uuid, error: &laravel::Error) -> laravel::Result<()> {
    let Some(workflow) = DocumentWorkflow::unscoped().find(workflow_id).await? else {
        return Ok(());
    };
    if workflow.signed_document_id.is_some() {
        return Ok(());
    }

    let reason = reason(error);
    DocumentWorkflowSigningAttempt::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowSigningAttempt::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowSigningAttempt::will_retry.eq(true),
        )
        .update()
        .will_retry(false)
        .await?;
    DocumentWorkflowAuditLog::record_by_system(&workflow, FAILED_ACTION, None, serde_json::json!({ "error": reason }))
        .await?;

    let organization = Tenant::find(workflow.tenant_id)
        .await?
        .map(|tenant| tenant.name)
        .unwrap_or_default();
    ops::alert(
        &format!("signing-failed:{}", workflow.id),
        &format!(
            "🚨 <b>A signed copy couldn't be made</b>\n{} · {}\n<code>{}</code>\nIt can be retried from the workflow's approvals page.",
            escape(&organization),
            escape(&workflow.name),
            escape(&reason)
        ),
    )
    .await
}

/// The audit-log action for making the signed copy, with its hash and seal in the metadata.
pub const CREATED_ACTION: &str = "workflow.signed_document_created";

/// The audit-log action for giving up on the signed copy. Kept out of the copy's own audit trail,
/// which records how the document was approved.
const FAILED_ACTION: &str = "workflow.signed_document_failed";

/// An error as kept with a try, short enough for a message.
fn reason(error: &laravel::Error) -> String {
    error.to_string().chars().take(1000).collect()
}

/// The trail pages the organization gets: typeset in each of the languages the workflow's audit
/// trail was saved with, with the `typst_audit_trail` flag, otherwise drawn, in English.
pub async fn trail_pages(
    workflow: &DocumentWorkflow,
    tenant: &Tenant,
    original: &Document,
    original_sha256: Option<&String>,
) -> laravel::Result<TrailPages> {
    let typeset = tenant.features().active(features::typst_audit_trail).await?;
    let history = history(workflow).await?;
    let clock = Clock::of(tenant);
    let trail = |wording: &Wording| trail(workflow, tenant, original, original_sha256, &history, &clock, wording);
    if !typeset {
        return Ok(TrailPages::Drawn(trail(&Wording::english())));
    }

    let rtl: HashSet<String> = Language::of_audit_trail(&workflow.audit_trail_languages)
        .await?
        .into_iter()
        .filter(|language| language.direction == LanguageDirection::Rtl)
        .map(|language| language.code)
        .collect();

    Ok(TrailPages::Typeset(
        workflow
            .audit_trail_languages
            .iter()
            .map(|code| {
                trail(&Wording {
                    code: code.clone(),
                    rtl: rtl.contains(code),
                })
            })
            .collect(),
    ))
}

/// What the trail records, loaded once for every language it's written in.
struct History {
    creator: User,
    logs: Vec<DocumentWorkflowAuditLog>,
    /// The workflow's levels in order, each with its signatories.
    levels: Vec<(DocumentWorkflowLevel, Vec<DocumentWorkflowParticipant>)>,
}

async fn history(workflow: &DocumentWorkflow) -> laravel::Result<History> {
    let creator = User::find_or_fail(workflow.created_by_user_id).await?;

    let logs = DocumentWorkflowAuditLog::unscoped()
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowAuditLog::action.ne(FAILED_ACTION),
        )
        .with((DocumentWorkflowAuditLog::user, DocumentWorkflowAuditLog::impersonator))
        .order_by(DocumentWorkflowAuditLog::created_at.asc())
        .order_by(DocumentWorkflowAuditLog::id.asc())
        .get()
        .await?;
    let logs = owned_by(logs, workflow.tenant_id)?;

    let levels = DocumentWorkflowLevel::unscoped()
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflowLevel::level.asc())
        .get()
        .await?;
    let levels = owned_by(levels, workflow.tenant_id)?;

    let level_ids: Vec<uuid::Uuid> = levels.iter().map(|level| level.id).collect();
    let mut participants: HashMap<uuid::Uuid, Vec<DocumentWorkflowParticipant>> = HashMap::new();
    for participant in DocumentWorkflowParticipant::unscoped()
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .with(DocumentWorkflowParticipant::user)
        .get()
        .await?
    {
        participants
            .entry(participant.document_workflow_level_id)
            .or_default()
            .push(participant);
    }
    let levels = levels
        .into_iter()
        .map(|level| {
            let participants = owned_by(participants.remove(&level.id).unwrap_or_default(), workflow.tenant_id)?;
            Ok((level, participants))
        })
        .collect::<laravel::Result<_>>()?;

    Ok(History { creator, logs, levels })
}

/// Everything that happened on the way to the approval, for the pages after the document, in
/// `wording`'s language. People and the organization are named as the history recorded them, in
/// that language where it kept a name in it, otherwise as they're named in English.
fn trail(
    workflow: &DocumentWorkflow,
    tenant: &Tenant,
    original: &Document,
    original_sha256: Option<&String>,
    history: &History,
    clock: &Clock,
    wording: &Wording,
) -> Trail {
    let w = wording;
    let History { creator, logs, levels } = history;
    let verify_url = url_on(
        &laravel::config().app.url,
        &tenant.domain,
        &verifications::public_page::path(),
    );
    let when = |timestamp: Option<&Timestamp>| timestamp.map_or_else(|| "—".to_string(), |at| clock.both(at));

    let organization = organization(tenant, logs, w);
    let creator_name = logs
        .iter()
        .find(|log| log.action == "workflow.created")
        .and_then(|log| alias(&log.actor_aliases, w))
        .unwrap_or_else(|| creator.name.clone());

    let workflow_section = Section {
        heading: w.say("Workflow").into(),
        entries: vec![
            field(w.say("Name"), &w.isolate(&workflow.name)),
            mono(w.say("Workflow ID"), &workflow.id.to_string()),
            field(w.say("Type"), w.say("Electronic signature")),
            field(w.say("Organization"), &w.isolate(&organization)),
            field(
                w.say("Created by"),
                &w.fill("{0} <{1}>", &[&creator_name, &creator.email]),
            ),
            mono(w.say("Created"), &clock.both(&workflow.created_at)),
            mono(w.say("Started"), &when(workflow.started_at.as_ref())),
            mono(w.say("Approved"), &when(workflow.completed_at.as_ref())),
        ],
    };

    let document_section = Section {
        heading: w.say("Original document").into(),
        entries: vec![
            field(w.say("File name"), &w.isolate(&original.original_filename)),
            mono(w.say("Document ID"), &original.id.to_string()),
            Entry::PageCount {
                label: w.say("Pages").into(),
                value: Some(w.say("{pages}, followed by this audit trail").into()),
            },
            mono("SHA-256", original_sha256.map_or("—", String::as_str)),
            Entry::Note(
                w.say(
                    "The original is kept unchanged. This signed copy's own SHA-256 is recorded with the workflow in Paperless; a file can't contain its own hash.",
                )
                .into(),
            ),
            Entry::Note(w.fill(
                "To check that a copy is this signed copy, open {0} and choose the file.",
                &[&verify_url],
            )),
        ],
    };

    let mut signatories = Vec::new();
    for (level, participants) in levels {
        let number = level.level.to_string();
        signatories.push(Entry::Subheading(match &level.name {
            Some(name) => w.fill("Level {0}: {1}", &[&number, name]),
            None => w.fill("Level {0}", &[&number]),
        }));

        for participant in participants {
            let (name, email) = participant.signatory();
            let name = alias(&participant.decided_aliases, w).unwrap_or(name);
            let decided = when(participant.decision_at.as_ref());
            signatories.push(field(w.say("Signatory"), &w.fill("{0} <{1}>", &[&name, &email])));
            signatories.push(field(
                w.say("Decision"),
                &w.fill(
                    match participant.status {
                        ParticipantStatus::Pending => "Pending at {0}",
                        ParticipantStatus::Approved => "Approved at {0}",
                        ParticipantStatus::Rejected => "Rejected at {0}",
                    },
                    &[&decided],
                ),
            ));
            signatories.push(field(
                w.say("Identity confirmed"),
                w.say(match participant.identity_confirmed_with {
                    Some(IdentityConfirmation::TwoFactor) => "With a two-factor code",
                    Some(IdentityConfirmation::Password) => "With their password",
                    None => "No, only signed in",
                }),
            ));
            signatories.push(mono(
                w.say("Signature SHA-256"),
                participant.user_signature_sha256.as_deref().unwrap_or("—"),
            ));
        }
    }

    let events = logs.iter().map(|log| event(log, clock, w)).collect();

    Trail {
        title: w.say("Audit trail").into(),
        subtitle: w.fill(
            "How “{0}” was approved: the workflow, the document, who signed it, and every recorded event, oldest first. {1}",
            &[&workflow.name, &clock.explained(w)],
        ),
        sections: vec![
            workflow_section,
            document_section,
            Section {
                heading: w.say("Signatories").into(),
                entries: signatories,
            },
            Section {
                heading: w.say("Events").into(),
                entries: events,
            },
        ],
        footer: w.fill("Paperless audit trail · workflow {0}", &[&workflow.id.to_string()]),
        language: w.code.clone(),
        rtl: w.rtl,
    }
}

/// The name the history kept in the trail's language, if it kept one.
fn alias(aliases: &Option<serde_json::Value>, wording: &Wording) -> Option<String> {
    Some(aliases.as_ref()?.get(&wording.code)?.as_str()?.to_string())
}

/// The organization as the history recorded it, from the latest entry, so renaming it later
/// doesn't change a copy made again. Today's name only for a workflow with no entries.
fn organization(tenant: &Tenant, logs: &[DocumentWorkflowAuditLog], wording: &Wording) -> String {
    let recorded = logs.iter().rev().find_map(|log| {
        let name = alias(&log.tenant_aliases, wording).or_else(|| log.tenant_name.clone())?;
        Some((name, log.tenant_domain.clone()))
    });
    let (name, domain) = recorded.unwrap_or_else(|| (tenant.name.clone(), Some(tenant.domain.clone())));

    match domain {
        Some(domain) => format!("{name} ({domain})"),
        None => name,
    }
}

fn event(log: &DocumentWorkflowAuditLog, clock: &Clock, w: &Wording) -> Entry {
    let mut details = Vec::new();
    let actor = match log.actor() {
        Some((name, email)) => {
            details.push(w.isolate(&email));
            alias(&log.actor_aliases, w).unwrap_or(name)
        }
        None => "Paperless".to_string(),
    };
    if let Some((name, email)) = log.impersonated_by() {
        let name = alias(&log.impersonator_aliases, w).unwrap_or(name);
        details.push(w.fill("Done by {0} <{1}>, impersonating them", &[&name, &email]));
    }
    details.extend(
        log.details_in(&|english| w.say(english).to_string(), &|english, values| {
            w.fill(english, values)
        }),
    );
    if let Some(ip_address) = log.ip_address.as_deref() {
        details.push(match log.user_agent.as_deref() {
            Some(agent) => w.fill("From {0} · {1}", &[ip_address, agent]),
            None => w.fill("From {0}", &[ip_address]),
        });
    }

    Entry::Event {
        at: utc(&log.created_at),
        local: clock.local(&log.created_at),
        title: titled(log, &actor, w),
        details,
    }
}

/// What `log` says happened, in `w`'s language, naming who did it as the history kept them: the
/// approvals page and the dashboard show the same.
pub fn activity_title(log: &DocumentWorkflowAuditLog, w: &Wording) -> String {
    let actor = match log.actor() {
        Some((name, _)) => alias(&log.actor_aliases, w).unwrap_or(name),
        None => "Paperless".to_string(),
    };
    titled(log, &actor, w)
}

fn titled(log: &DocumentWorkflowAuditLog, actor: &str, w: &Wording) -> String {
    match described(&log.action) {
        Some(phrase) => w.fill(phrase, &[actor]),
        None => format!("{actor} {}", log.action),
    }
}

/// What an audit-log action says happened, with `{0}` for who did it.
fn described(action: &str) -> Option<&'static str> {
    Some(match action {
        "workflow.created" => "{0} created the workflow",
        "workflow.updated" => "{0} changed the draft",
        "workflow.fields_placed" => "{0} placed the signature boxes",
        "signatory.added" => "{0} added a signatory",
        "signatory.removed" => "{0} removed a signatory",
        "workflow.started" => "{0} started the workflow",
        "participant.approved" => "{0} approved and signed",
        "participant.rejected" => "{0} rejected the document",
        "level.activated" => "{0} completed a level, and the next one started",
        "workflow.approved" => "{0} gave the final approval",
        "workflow.signed_document_created" => "{0} made the signed copy",
        "reminder.sent" => "{0} reminded a signatory",
        "workflow.discarded" => "{0} discarded the draft",
        "workflow.recalled" => "{0} recalled the workflow",
        "workflow.cancelled" => "{0} cancelled the workflow",
        "recall.requested" => "{0} asked to recall the workflow",
        "recall.approved" => "{0} approved the recall",
        "recall.refused" => "{0} refused the recall, so the workflow carries on",
        "recall.withdrawn" => "{0} withdrew the recall request",
        "workflow.signed_document_failed" => "{0} couldn't make the signed copy",
        "deadline.passed" => "A signatory's deadline passed",
        _ => return None,
    })
}

/// How the trail writes times: in UTC, and in the organization's timezone too unless that's UTC.
/// The timezone is the one set when the copy is made.
struct Clock {
    timezone: Option<String>,
}

impl Clock {
    fn of(tenant: &Tenant) -> Self {
        let timezone = Some(tenant.timezone.clone()).filter(|name| name != "UTC" && Tenant::is_timezone(name));
        Self { timezone }
    }

    /// What the subtitle says about times.
    fn explained(&self, wording: &Wording) -> String {
        match &self.timezone {
            Some(timezone) => wording.fill(
                "Times are UTC, with the organization's time ({0}) beside them.",
                &[timezone],
            ),
            None => wording.say("Times are UTC.").to_string(),
        }
    }

    /// `timestamp` in the organization's timezone, with its offset from UTC.
    fn local(&self, timestamp: &Timestamp) -> Option<String> {
        let zoned = timestamp.in_tz(self.timezone.as_deref()?).ok()?;
        Some(zoned.strftime("%Y-%m-%d %H:%M:%S %:z").to_string())
    }

    /// The calendar day of `timestamp` in the organization's timezone, with the zone, such as
    /// `2026-12-13 +05`, or `2026-12-12 UTC` for an organization on UTC.
    fn day(&self, timestamp: &Timestamp) -> String {
        self.timezone
            .as_deref()
            .and_then(|timezone| timestamp.in_tz(timezone).ok())
            .map(|zoned| zoned.strftime("%Y-%m-%d %Z").to_string())
            .unwrap_or_else(|| format!("{} UTC", utc_day(timestamp)))
    }

    /// `timestamp` in UTC, then in the organization's timezone.
    fn both(&self, timestamp: &Timestamp) -> String {
        match (self.local(timestamp), &self.timezone) {
            (Some(local), Some(timezone)) => format!("{} · {} {timezone}", utc(timestamp), &local[..19]),
            _ => utc(timestamp),
        }
    }
}

/// `YYYY-MM-DD HH:MM:SS UTC`, to the second.
fn utc(timestamp: &Timestamp) -> String {
    timestamp.strftime("%Y-%m-%d %H:%M:%S UTC").to_string()
}

fn field(label: &str, value: &str) -> Entry {
    Entry::Field {
        label: label.into(),
        value: value.into(),
        mono: false,
    }
}

fn mono(label: &str, value: &str) -> Entry {
    Entry::Field {
        label: label.into(),
        value: value.into(),
        mono: true,
    }
}

/// What one signatory approved with: the image recorded when they signed, their boxes, and
/// what they typed into their text boxes, by box.
struct RecordedSignature {
    image: Vec<u8>,
    signed_at: Option<Timestamp>,
    fields: Vec<DocumentWorkflowField>,
    texts: HashMap<uuid::Uuid, String>,
}

async fn recorded_signatures(workflow: &DocumentWorkflow) -> laravel::Result<Vec<RecordedSignature>> {
    let levels = DocumentWorkflowLevel::scoped(workflow.tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow.id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .select_column(DocumentWorkflowLevel::id);
    let participants = DocumentWorkflowParticipant::unscoped()
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(levels)
                & DocumentWorkflowParticipant::status.eq(ParticipantStatus::Approved)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .with(DocumentWorkflowParticipant::user_signature_document)
        .get()
        .await?;
    let participants = owned_by(participants, workflow.tenant_id)?;

    let participant_ids: Vec<uuid::Uuid> = participants.iter().map(|participant| participant.id).collect();
    let mut fields: HashMap<uuid::Uuid, Vec<DocumentWorkflowField>> = HashMap::new();
    for field in DocumentWorkflowField::unscoped()
        .filter(
            DocumentWorkflowField::document_workflow_participant_id.is_in(&participant_ids)
                & DocumentWorkflowField::deleted_at.is_null(),
        )
        .get()
        .await?
    {
        fields
            .entry(field.document_workflow_participant_id)
            .or_default()
            .push(field);
    }
    let field_ids: Vec<uuid::Uuid> = fields.values().flatten().map(|field| field.id).collect();
    let mut values: HashMap<uuid::Uuid, DocumentWorkflowFieldValue> = DocumentWorkflowFieldValue::unscoped()
        .filter(DocumentWorkflowFieldValue::document_workflow_field_id.is_in(&field_ids))
        .get()
        .await?
        .into_iter()
        .map(|value| (value.document_workflow_field_id, value))
        .collect();

    let mut signatures = Vec::new();
    for participant in participants {
        let missing = || {
            laravel::Error::msg(format!(
                "Signatory {} of workflow {} has no recorded signature.",
                participant.user_id, workflow.id
            ))
        };

        let link = participant.user_signature_document.as_ref().ok_or_else(missing)?;
        link.ensure_belongs_to(workflow.tenant_id)?;
        let document = Document::unscoped().find_or_fail(link.document_id).await?;
        document.ensure_belongs_to(workflow.tenant_id)?;
        document.ensure_stored_in_its_folder()?;
        let image = storage::get(&document.storage_key).await?.to_vec();

        // The image must be exactly the one recorded when they approved.
        if participant.user_signature_sha256.as_deref() != Some(digest::sha256(&image).as_str()) {
            return Err(laravel::Error::msg(format!(
                "Signatory {}'s signature for workflow {} doesn't match the one they signed with.",
                participant.user_id, workflow.id
            )));
        }

        let fields = owned_by(fields.remove(&participant.id).unwrap_or_default(), workflow.tenant_id)?;
        let typed = fields.iter().filter_map(|field| values.remove(&field.id)).collect();
        let texts = owned_by(typed, workflow.tenant_id)?
            .into_iter()
            .map(|value| (value.document_workflow_field_id, value.value))
            .collect();

        signatures.push(RecordedSignature {
            image,
            signed_at: participant.decision_at,
            fields,
            texts,
        });
    }

    Ok(signatures)
}

/// Signature and initials boxes get the signature image, date boxes the day they signed (in the
/// organization's timezone, or in UTC for a UTC date box), and text boxes what they typed; an
/// optional one left empty stays empty.
/// `image` is the index of the signatory's image among those sent with the stamps.
fn stamp_for(field: &DocumentWorkflowField, image: usize, signed: &RecordedSignature, clock: &Clock) -> Option<Stamp> {
    let content = match field.r#type {
        WorkflowFieldType::Signature | WorkflowFieldType::Initials => StampContent::Image(image),
        WorkflowFieldType::Date => StampContent::Text(clock.day(signed.signed_at.as_ref()?)),
        WorkflowFieldType::DateUtc => StampContent::Text(format!("{} UTC", utc_day(signed.signed_at.as_ref()?))),
        WorkflowFieldType::Text => StampContent::Text(signed.texts.get(&field.id)?.clone()),
    };

    Some(Stamp {
        page: u32::try_from(field.page).ok()?,
        x: field.x.to_f64()?,
        y: field.y.to_f64()?,
        width: field.width.to_f64()?,
        height: field.height.to_f64()?,
        rotation: f64::from(field.rotation),
        content,
    })
}

/// The calendar day of `timestamp` in UTC, as `YYYY-MM-DD`.
fn utc_day(timestamp: &Timestamp) -> String {
    timestamp.strftime("%Y-%m-%d").to_string()
}

fn signed_filename(original: &str) -> String {
    let stem = original
        .strip_suffix(".pdf")
        .or_else(|| original.strip_suffix(".PDF"))
        .unwrap_or(original);

    format!("{stem}-signed.pdf")
}
