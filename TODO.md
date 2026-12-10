# Paperless — Roadmap

Open work only. What's already built, and how it works, is in [`docs/features.md`](docs/features.md). The workflow design (schema, lifecycle, eligibility) is in [`docs/workflow-design.md`](docs/workflow-design.md), and the plan for running workflow actions as jobs with live updates is in [`docs/workflow-actions.md`](docs/workflow-actions.md). "Design §N" refers to sections of the workflow design.

When an item is finished, delete it here and describe it in `docs/features.md` (the `updating-roadmap` skill has the steps).

## Next up

- [ ] **Changing signatories mid-flow.** Remove a participant from a running workflow by soft removal, and re-add them with a fresh `pending` participation, without rewriting earlier decisions (design §5, §13.10–11).
    - [ ] Partial unique index on `(document_workflow_level_id, user_id) WHERE deleted_at IS NULL`, replacing physical deletion with soft deletion.
    - [ ] Rules: a running level keeps at least one active participant; removal never changes a completed decision or silently advances a level; decide what happens to a removed participant's boxes.
    - [ ] Lock the workflow row first, as decisions and recalls do, and re-evaluate the level's progress in the same transaction.
    - [ ] Audit entries and a notification for removal and re-addition.
    - [ ] Add removal/re-addition races to `laravel dev:workflow-races`.
- [ ] **Cancel a running workflow.** `WorkflowAction::Cancel` and the `cancelled` status exist, but nothing cancels yet: a route, who may cancel, an audit entry and a notification to signatories (design §9).
- [ ] **Audit every workflow action.** Draft edits (`PUT /workflows/{id}`) and box placement (`PUT /workflows/{id}/fields`) write no audit entry; cancellation and participant changes will need one when they land.
- [ ] **Workflows don't get stuck when a signatory leaves.** Removing someone from an organization (`TenantUser::remove`) takes away their roles, grants, groups and shares, but not their place as a signatory: if they're in a running workflow's active level, they can't sign any more and nothing can move it on. Disabling an account does the same.
    - [ ] Before removing or disabling someone, show the running workflows they're a pending signatory in, and ask to replace them first (depends on changing signatories mid-flow, above).
    - [ ] An admin action to replace a departed or disabled signatory with another member, audited like any participant change.
    - [ ] An organization alert (see Organizations and platform) for workflows waiting on someone who can no longer sign, and the same on the workflow's approvals page for its creator.
- [ ] **Two-factor sign-in.** A signature only proves someone was signed in to that account, so a stolen password is a forged signature. An authenticator app (TOTP) with recovery codes, and passkeys (WebAuthn) later.
    - [ ] Set up and removed under Settings; recovery codes shown once and stored hashed; changes recorded in the user log.
    - [ ] Organizations can require it for their members (a platform admin, or an organization setting), and platform admins always need it. Members without it are asked to set it up at their next sign-in.
    - [ ] Signing in asks for the code after the password; rate limited like `/login`; the impersonation and registration handoffs keep working.

## Workflows

- [ ] **Encrypt the signed copy.** A per-workflow toggle, "Encrypt the signed copy", offered only in organizations where a platform admin switched on the `encrypted_signed_copies` flag (`Tenant`-scoped). Kept on the workflow (`document_workflows.encrypt_signed_copy`, in its create migration while not live), set while it's a draft and fixed once it starts; `signing::sign` and the Retry button honour it.
    - [ ] `signing::sign` encrypts the finished copy with AES-256 through lopdf (`Document::encrypt`, already a dependency), after the audit-trail pages, so they're inside it. The copy's SHA-256 is of the encrypted file, so the verify page and downloads match it. Printing stays allowed, so people can always make an unencrypted copy with "Print to PDF".
    - [ ] Password policy, to decide: a random owner password nobody is given (the file opens freely, but compliant readers refuse edits; deters casual edits, doesn't stop them), or a password needed to open it too (random and shown once to the creator, or set per organization). Either way, never stored in plain text.
    - [ ] Tell people what it means before they choose it, in the workflow builder and again on the approvals page: an encrypted copy can't be uploaded to Paperless or put through another workflow; to use it again, print it to PDF and upload that.
    - [ ] The upload check already refuses password-protected PDFs ("is password-protected"); add the same hint there: "If this is an encrypted signed copy, print it to PDF and upload that."
    - [ ] The audit log records that the copy was encrypted (`workflow.signed_document_created` metadata), and the approvals page and workflow properties show it.
    - [ ] Tests: the copy is encrypted only when the toggle is on and the organization allows it; it still opens and prints; uploading it is refused with the hint; the toggle can't change once the workflow starts.
- [ ] **Confirm identity when signing.** "Approve and sign" re-asks for the password, or the two-factor code once that exists, unless it was given in the last few minutes, so a signature means the signatory was there, not only an open session. The audit entry records that it was confirmed and how.
- [ ] **Record where each decision came from.** Workflow audit entries keep the IP address and browser (`ip_address`, `user_agent`), as impersonation logs already do, shown on the approvals page and in the signed PDF's audit trail. Add the columns to the audit-log create migration (not live yet).
- [ ] More races in `laravel dev:workflow-races`: a recall approved while it's withdrawn, a signed-copy retry while the queued one runs, box placement while the draft starts, and a draft edit while it starts. (Covered now: duplicate and simultaneous approvals, approval and rejection, approval and recall, two recalls, two starts, two creates, discard and start.)
- [ ] Workflow comments (design §7): owners and eligible participants, separate from rejection reasons, with a notification type.
- [ ] Text boxes record what a signatory typed. They're placed but stay empty: needs a separate model for completed field values, keeping placements as definitions (design §13.6, §15).
- [ ] Document deactivation (tenant) and deletion (platform), including what happens to an ongoing workflow (design §2).
- [ ] Named guards for active level and active participant membership (`ensure_can_approve` and the like), used by decisions and participant changes (design §16).
- [ ] Notification types for level activated (to the creator), cancellation, participant removal and comments.
- [ ] Decide whether drafts expire, and how long they're kept (design §13.8).

## Documents and uploads

- [ ] **Record who viewed and downloaded each document.** Download links (`documents/download_link_query.rs`, the signed copy's, folders') are handed out with no record. Log each one (who, which document, when, IP, through which share or permission), shown on the document's properties to its owner and to holders of `documents.view_any`.
- [ ] **Verify a signed PDF.** A public page where anyone drops a PDF (or pastes its SHA-256) and is told whether it matches a signed copy or original Paperless recorded, and only that: "This is the signed copy of a document approved on …", with no names, organization or contents unless they're signed in and allowed to see it. Hashed in the browser, so the file never leaves their machine. Rate limited.
- [ ] **Queue the upload webhook's work.** `POST /api/webhooks/rustfs` (`documents/upload_end_action.rs`) finds the document, downloads and checks the file, and saves the result inside the request. Make it only check the token and records, then dispatch a `FinishUpload { key }` job per object and answer at once; the job runs `uploads::finish` with retries and backoff, so a slow or failed storage read is retried instead of failing the webhook. `uploads::finish` already skips completed or deleted documents, so a repeated event is harmless.
    - [ ] The queue is in Postgres too, so this doesn't help when the database itself is down: dispatching fails too; the spool below covers that.
    - **Found (2026-12-10, local `rustfs/rustfs:latest`):** RustFS retries a webhook that answers `500`. A test upload outside `documents/` was posted, refused three times, and retried every 5 seconds until the fourth post succeeded (18:36:23, :28, :33, then `200` at :38). Before sending it probes the endpoint with `HEAD`.
    - [ ] Still to find out: how many retries before it gives up and whether the interval grows (fail for longer, say 10 minutes); whether events are held while the app is down and delivered once it's back; whether they survive a RustFS restart (the queue directory suggests so); and whether production's pinned `rustfs/rustfs:1.0.7` behaves the same as local `latest`.
    - [ ] **Spool upload events when the database is down,** so there are two ways back. When the webhook can't reach the database, it writes each `documents/` event to the spool bucket (`webhooks/<sha256 of the object key>.json`) and answers `500`. Then either RustFS's retry delivers the event once the app is back, or the spool is drained: by a scheduled job once the database answers again, or by hand with `uploads:drain-spool`. `uploads::finish` skips completed documents, so whichever comes second does nothing; the spool file is deleted once its document is complete.
        - [ ] The key is derived from the object key, so RustFS's retries during the outage (every 5 seconds per pending upload) find the spool file already there and only answer `500`, instead of writing it again or piling up copies.
        - [ ] Spool files go to their own bucket (`AWS_SPOOL_BUCKET`, say `paperless-spool`, created by `setup`) with no notification configured, so writing one never calls the app: no stampede of events between storage and the server while it's struggling. Today every object created anywhere in the main bucket fires the webhook.
        - [ ] Also limit the main bucket's notification to `documents/` in `setup` (an S3 key filter): uploads, signatures and logos all live under `documents/<organization>/`, and nothing else should call the app. Check that RustFS honours notification filter rules; events outside `documents/` are still answered `200` without touching the database, in case one gets through.
        - [ ] `CheckStaleUploads` stays the last backstop, for an event lost on both paths.
        - [ ] Only a database outage answers `500`. Any other failure (a bug, a file that won't read) answers `200`, logs it and alerts ops, leaving `CheckStaleUploads` to settle the upload: RustFS retries a `500` every 5 seconds and hasn't been seen to give up, so a permanent error would otherwise repeat forever. Queueing the work (above) gets this for free: the webhook answers `200` once the job is queued, and the job has its own retry limit.
        - [ ] Notice a stuck drain: an ops alert when spool files are older than 30 minutes, and `storage:audit` covers the spool bucket.
        - [ ] Draining runs from the scheduler, which can only run once the database is back (its single-runner lock is in the database too), and as soon as maintenance mode is switched off, so uploads from the window arrive without waiting for the next scheduled run.
        - [ ] Check how RustFS probes the real app: it sends `HEAD` before posting, and the app likely answers `405` on the webhook route. Find out whether that marks the app offline (events held in RustFS's queue instead of sent); if so, answer `HEAD` with `200`.
        - [ ] Signatures are uploaded under `documents/` and finished by the same webhook, so the spool covers them; test with a signature as well as a PDF.
        - [ ] Tests: with the database unreachable, the webhook spools and answers `500`; draining completes the upload and deletes the file; a later retry of the same event changes nothing; writing to the spool bucket calls no webhook; an event outside `documents/` is answered `200` without the database.

## Reliable communication

Nothing that was committed should lose its message because a send failed. Every channel already goes through the queue after the commit: Telegram notifications as `SendTelegramNotification`, email with `mail::to(…).queue(…)`, and broadcast events, which the framework queues unless marked `immediately`. What's missing is the guarantee and the record. The queue push happens after the commit, so if it fails (the framework returns the error with the changes kept) or the process dies first, the message is never queued; and `notification_deliveries` rows are written `Sent` before anything has gone out, so a failed email or Telegram message leaves no trace.

- [ ] **Deliveries as an outbox.** The `notification_deliveries` row, already written in the same transaction as the change, becomes the record of what must go out: `pending` until its channel job confirms, then `sent`, or `failed` once retries run out, with attempts, last error and sent time. In-app deliveries are the inbox, and count as sent once committed.
    - [ ] Channel jobs take the delivery id, load the delivery and mark it, so a job never acts on a delivery that was rolled back or already sent (at least once: a crash between sending and marking can still send twice).
    - [ ] Until then: when the queue push fails after the commit, `db::transaction` returns the error although the change committed. A signatory sees an error for a decision that was recorded, and retrying says they've already decided. Decisions, starts and recalls should treat a post-commit push failure as logged-and-recovered, not as a failed request.
    - [ ] A scheduled sweep requeues deliveries still `pending` after a few minutes, covering a failed push or a crash between commit and queue, as `CheckStaleUploads` does for uploads.
    - [ ] Retries with backoff for email and Telegram; settle on per-channel limits.
- [ ] **Every notification that wasn't sent is still recorded, with why.** Settings are already covered: a channel turned off by the platform, the organization or the member is a `skipped` delivery with `skipped_by`. But Telegram is dropped before any row is written when the platform's `telegram` switch is off, the organization hasn't opted in (`telegram_notifications`), or the member hasn't connected it.
    - [ ] Write a `skipped` delivery for every channel the notification type uses, with a reason: turned off by a setting (and whose, as now), channel off on the platform, organization not opted in, or not connected.
    - [ ] Show the reason on the organization's and the platform's Notifications pages, beside sent and skipped.
- [ ] **Failures are visible.** Failed deliveries show on the organization's and the platform's Notifications pages with a Retry, and the ops health check alerts on them (beside failed jobs and missing signed copies).
- [ ] **Bounced email is recorded.** Resend and SES report bounces and complaints by webhook; today a bounced email still counts as sent. Mark the delivery `failed` with the reason, show it on the Notifications pages, and tell organization admins when a member's address keeps bouncing.
- [ ] **Broadcasts are hints.** The inbox and page data stay the source of truth: the bell's count and lists are rebuilt from the server on load and on socket reconnect, so a lost broadcast only delays an update (see also "Refetch on socket reconnect" under Async workflow actions).
- [ ] **Queue the last direct sends.**
    - [ ] The Telegram connection code (`TelegramAccount`, sent inside the request).
    - [ ] Ops alerts (`ops::alert`): it claims the once-an-hour key before posting, so a failed post silences the alert for an hour. Queue the post, and claim the key only once it's sent.
- [ ] Decide whether account email outside notifications (password resets, registration codes, set-your-password links) needs the same record. They're queued, but leave nothing behind if the job fails; registration codes have no organization or user yet.
- [ ] Tests: a rolled-back change sends nothing; a failed send marks the delivery failed and retries; the sweep requeues a stuck delivery once; a retried job doesn't send a delivery that's already sent.

## Notification channels

- [ ] **WhatsApp as a notification channel,** alongside in-app, email and Telegram, through Meta's WhatsApp Business Platform (Cloud API). Built like Telegram: a platform switch (`whatsapp`), each organization opting in (`whatsapp_notifications`), members connecting their own number, and the usual per-notification settings and `notification_deliveries` records.
    - [ ] Unlike Telegram, a business can only start a conversation with a message template Meta has approved. Each `NotificationType` needs its template, with the organization, title and link as parameters, and a type without one can't use WhatsApp.
    - [ ] Connecting: the member enters their number (E.164), Paperless sends a one-time code by template, and they enter it under Settings → WhatsApp. That records their opt-in, which WhatsApp requires; store the number, when it was verified, and when they opted out.
    - [ ] Messages are queued (`SendWhatsAppNotification`) and recorded like every channel (see Reliable communication), with Meta's delivery and failure statuses taken from its webhook.
    - [ ] Messages cost money per template message, unlike the other channels: decide who pays, and whether `tenant_configs` limits them per organization.
    - [ ] Setup: a Meta business account, a verified sender number and templates per environment; add a `whatsapp:setup` command like `telegram:setup`, and ops alerts when sending fails.
- [ ] **SMS as a notification channel,** once there's a reason, through the framework's SMS support (its `log` sender works the same way for development). Same shape as WhatsApp: platform switch, organization opt-in, a number verified by one-time code, queued and recorded deliveries. Messages cost money here too, so the same question of who pays applies; one verified number could serve both channels.

## Data integrity

- [ ] **Fold the migrations into their tables, before going live.** Nothing is deployed for real yet, so columns, indexes and triggers added later belong in the migration that creates their table, and backfills like the one in `2026_12_10_190000_record_names_on_workflow_history.rs` can go. Ten migrations only alter or patch earlier ones: `add_kind_to_documents`, `add_impersonator_id_to_document_workflow_audit_logs`, `add_disabled_at_to_users`, `add_version_to_document_workflows`, `require_version_increments`, `add_logo_document_id_to_tenants`, `add_protected_to_roles`, `enforce_one_ongoing_workflow_per_document`, `add_upload_check_attempts_to_documents`, `record_names_on_workflow_history`.
    - [ ] `tenants.logo_document_id` references `documents`, which is created after `tenants`: keep that foreign key in its own migration, or add it in the `documents` migration.
    - [ ] Add the `CHECK` constraints below in the same pass.
    - [ ] Every existing database needs rebuilding afterwards, since recorded migrations will no longer match: locally `migrate:fresh` then `setup:fresh:dev`. The test deployment refuses `migrate:fresh` (production), so drop its database volume and run `setup:fresh:prod`, which only runs `migrate --force`. `tests/` must pass on the result.
    - [ ] From going live, migrations are forward-only again, as the `database-and-models` skill says.
- [ ] **State changes guard themselves in the database.** Decisions are safe today only because every writer locks the workflow row first (`approval::decide_in_transaction`); the participant and level updates are unconditional (`WHERE id = ?`). Make each one a compare-and-swap on the status it expects (`WHERE status = 'pending'` for the participant, `'active'` for the level being completed, `'pending'` for the one being activated) and abort with `409` when it changes no row, as `versioned_update` already does for the workflow. Then a missed lock in future code fails instead of double-advancing. Same for recalls.
- [ ] `CHECK` constraints: `max_level > 0`, `current_level` between 1 and `max_level`, `level > 0`, `page > 0`, field coordinates in range (design §3, §4, §6).
- [ ] At most one active level per workflow: a partial unique index on `document_workflow_levels (document_workflow_id) WHERE status = 'active' AND deleted_at IS NULL`.
- [ ] Decide whether status transitions (workflow, level, participant) are enforced by a database trigger, like `require_version_increments`, or left to the conditional updates above.

## Access control

- [ ] Rename a document through a policy: `documents/rename_action.rs` is the last handler checking `Document::is_uploaded_by` directly.
- [ ] Department-head access to workflows and documents: define who counts as a department head, then widen the policies (`src/models/document_workflow.rs` notes where).
- [ ] Use the organization checks (`ensure_belongs_to`, `ensure_stored_in_its_folder`) wherever code follows ids outside a request, as the signed copy does.
    - [ ] `notify` loads recipients by id and never checks they're members of the organization it notifies for.
    - [ ] Files read in the background: the signature upload listener, `uploads::finish` (webhook and `CheckStaleUploads`), logos.
    - [ ] Approvals and recalls, which load levels and participants through the workflow.
- [ ] Route-level tenant scoping for workflow children (levels, participants, fields) through their parent workflow.
- [ ] Let people see who else a shared folder is shared with (only the owner sees it now).

## Sign-in

Two separate features, both set by platform admins per organization: whether its members can find it from a shared sign-in page, and which email domains its members must use. An organization may use either, both or neither; neither feature reads the other's setting.

- [ ] **Organization discovery from the platform's sign-in page.** People who don't know their organization's URL sign in on the platform domain and are sent on to their organization. Today the platform domain signs in platform admins only (`tenancy::may_sign_in_at`), and everyone else must start at their organization's own URL.
    - [ ] A per-organization switch for discovery (a `Tenant`-scoped feature flag, switched from the Organizations page's Features drawer). Organizations without it keep sign-in on their own URL only; their admins see that URL on `/organization`.
    - [ ] Never reveal membership before authentication: the shared page gives the same answer for unknown emails, wrong passwords and organizations without discovery, and is rate limited like `/login`.
    - [ ] After sign-in, list the person's organizations that allow discovery. One goes straight there; several ask which. Carry the sign-in to the chosen domain with the single-use handoff link that registration and impersonation use (`registration::issue_handoff`), since the session cookie doesn't cross hosts.
    - [ ] Redirect only to an organization's stored domain (`Tenant::for_host` / `tenants.domain`), never to a host built from the email or the request.
    - [ ] Platform admins keep signing in on the platform domain as today, with their organizations offered alongside the platform.
    - [ ] Decide: the password is entered on the shared page (above), or the shared page only takes an email and sends a short-lived link that lets the person choose an organization, so passwords are entered only on an organization's own domain.
- [ ] **Required email domains per organization.** A platform-admin setting listing the email domains an organization's members must use (for example `acme.com`), or none for any address. Platform admins are exempt.
    - [ ] Enforce it wherever someone joins or changes email: adding members (`users.manage`), adding to an organization on the platform, the first admin when creating one, and editing a member's email (on the organization's Users page and the platform's All users page).
    - [ ] Existing members whose email is outside the domains stay members, but can't sign in until an admin changes their email to match. Their sign-in fails after the password is checked, with a message to contact their organization's admin, so it reveals nothing to anyone without the password. Turning the rule on or adding domains isn't refused because of them.
    - [ ] The Users page marks those members and can filter to them (beside the existing `can` and `impersonation_refusal` facts on each member).
    - [ ] While any remain, the organization has an alert naming how many, linking to the filtered Users page (see organization alerts below). It clears itself once none are left.

## Organizations and platform

- [ ] **Export and delete a person's data** (GDPR). A member, or an admin for them, downloads everything Paperless holds about them (account, memberships, uploads, signatures, decisions, notifications, logs). Deleting an account anonymizes it rather than erasing history: their name and email in audit entries, participations and the user log are replaced, signed copies stay as they were signed, and their own uploads follow the organization's retention rules.
- [ ] **Time zones.** Everything is stored in UTC and the signed PDF's audit trail stays in UTC, but people should read times in theirs: an organization default and a personal choice in Settings, used across the app and in emails, with the zone named where it matters.
- [ ] **Organization alerts.** Problems an organization's admins must fix, worked out from the current state each time rather than stored, so each one clears itself once fixed. Shown on `/organization` and in the app's announcement banner (see Deployment and operations) for members holding the permission the fix needs (`users.manage` for member problems).
    - [ ] First alert: members whose email breaks the required email domains (see Sign-in).
    - [ ] Decide whether the alerts also reach those admins as a notification (in-app, email, Telegram) when one first appears, through `notifications::notify` and its usual settings.
- [ ] **User logs.** An append-only `user_logs` table recording every change to a person's account, like the workflow audit log does for workflows: who changed it (and the impersonator, if any), in which organization, what changed (field, old and new value), and when, with names kept as they were.
    - [ ] Record: name and email changes (Settings, the organization's Users page, the platform's All users page), password changes and resets (that it happened, never the value), disabling and re-enabling sign-in, platform admin granted or removed, joining and leaving an organization, and connecting or disconnecting Telegram.
    - [ ] Show them on the user's page for admins: an organization sees its own entries (`users.manage`), platform admins see all.
    - [ ] Role assignments and direct permission grants write here too: assigned or granted, expiry set or changed, deactivated, reactivated, deleted. Their own tables keep only their current state, so this is their history.
- [ ] Bulk user upload from a CSV.
- [ ] `tenant_configs`: per-organization limits and plan, such as seats, subscription, and documents uploaded per term.

## Async workflow actions

The full design is in [`docs/workflow-actions.md`](docs/workflow-actions.md). Signed copies already have a durable pending marker, failure marker, retry and idempotency; the rest applies to every action.

- [ ] Shared domain function with an `ActionContext` (including `source`) for each workflow action; jobs as thin adapters.
- [ ] Typed error split: terminal domain errors vs retryable infrastructure errors, read by each job's retry policy.
- [ ] Redis processing key: set at acceptance, cleared in job middleware, TTL as a safety net; exposed in page props and list queries.
- [ ] A private workflow channel with pending, finished and failed events, sent after commit and after clearing Redis. (The existing `users.{id}` and `tenants.{id}.documents` channels are already private and authorized.)
- [ ] Event versioning and client-side rejection of stale events.
- [ ] Client pending-entry store (`sessionStorage`) whose expiry triggers a refetch; refetch on socket reconnect.
- [ ] Client-generated action ID echoed in events, optionally used as the idempotency key, with a friendly "already applied" for replays.
- [ ] Tests: sync failure leaves no state or audit row, retry only on transient errors, duplicate dispatch, lost-event recovery by refetch, cross-tenant channel and key isolation.

## Deployment and operations

- [ ] **Security headers.** Neither the app nor the Traefik config sets Content-Security-Policy, `Strict-Transport-Security`, `X-Frame-Options` / `frame-ancestors`, `X-Content-Type-Options` or `Referrer-Policy`; check what the framework sets itself first. Without `frame-ancestors`, the sign page could be framed by another site to trick someone into clicking (clickjacking). A CSP that allows the app's own scripts, the storage domain for uploads and PDFs, and the Reverb socket.
- [ ] **Semantic versioning.** Releases are numbered `MAJOR.MINOR.PATCH`: a patch for fixes, a minor version for new features, a major one for changes people must act on (a removed feature, a changed sign-in, a migration that needs work). Today releases are dated tags (`deploy-2026-12-09`) and `Cargo.toml` stays at `0.1.0`.
    - [ ] `Cargo.toml`'s `version` is the app's version; a release bumps it and tags the commit `v1.4.0`. `publish.yml` builds from `v*` tags (images tagged `1.4.0`, `1.4` and `latest`), and `deploy.sh` takes a version instead of a date. Decide whether to keep `deploy-*` tags working during the switch.
    - [ ] The version is shown in the sidebar footer (linking to the changelog), in the ops heartbeat and alerts, and on the platform's health page; read from `env!("CARGO_PKG_VERSION")`, so it always matches the running binary.
    - [ ] Stay below `1.0.0` until going live; `1.0.0` marks the first real release (and the point migrations become forward-only).
- [ ] **Changelog in the app.** A "What's new" item in the sidebar opens `/changelog`, showing `resources/changelog/whats-new.md` (what people using the app notice, in plain words), so people learn what changed in words written for them, not commit messages. `CHANGELOG.md` holds every change for developers and operators; both files exist and are kept by the `updating-roadmap` skill.
    - [ ] Platform admins also get a "Technical changes" tab on the page showing `CHANGELOG.md`, for operations and platform settings.
    - [ ] Both compiled into the binary (`include_str!`), so the page always matches the deployed version. Rendered to HTML on the server from Markdown, with raw HTML in them escaped, and styled with the app's typography.
    - [ ] A "new" dot on the sidebar item until someone opens the page after a release that added to `whats-new.md`: store the last version each person has seen (`users.changelog_seen_version`), compare it with the newest version in the file.
    - [ ] Optionally, a release posts an announcement banner ("Paperless 1.4 is out: see what's new") for a few days, using the announcement banners below.
- [ ] Pin the local RustFS to production's version: `infra/docker-compose.yml` runs `rustfs/rustfs:latest`, production pins `rustfs/rustfs:1.0.7`, so local behaviour (such as webhook retries) can differ from production and change without warning.
- [ ] **Announcement banners.** Platform admins post a banner across the top of the app for everyone (or for chosen organizations): a message, a level (info, warning, critical), when it shows and when it ends, and whether people can dismiss it. Shown to signed-in people through shared props and on the sign-in pages, kept current over the live connection. Organization alerts (see Organizations and platform) use the same banner.
- [ ] **Scheduled maintenance.** A maintenance window planned ahead and run gracefully, with platform admins carrying on throughout (the framework has no maintenance mode of its own).
    - [ ] Planning: platform admins schedule a window (start, expected end, message, whole platform or one organization) on a platform page or with `maintenance:schedule`. It posts an announcement banner straight away ("Paperless will be unavailable from … to …"), which counts down as the start approaches; optionally also a notification to every member, through the usual channels and settings.
    - [ ] Going down: a scheduler task checks every minute and switches maintenance on at the start. Optionally a read-only phase first (a few minutes, or the whole window): browsing and downloads still work, but uploads, decisions and edits are refused with the banner's message. Requests already running finish; only new ones are refused.
    - [ ] While on: the Web group answers `503` with an Inertia maintenance page (message, expected end, `Retry-After`). JSON endpoints answer the same, and the frontend shows the maintenance page instead of a generic error. Platform admins pass through with a banner that it's on. Switching on creates a secret bypass link, shown to the admin who switched it on, so testers or an organization's admin can check things before it's switched off; it stops working when maintenance ends.
    - [ ] Coming back: switched off by hand (`maintenance:up` or the page), not by the clock. An ops alert if it's still on past the expected end; the banner then says it's taking longer. Pages left open reload or reconnect their live updates.
    - [ ] Switching it on or off at once, without a schedule, works too: a platform flag (`maintenance`, recorded in `feature_changes` like every flag), optionally `Tenant`-scoped for one organization.
    - [ ] Switches that don't need the database, since production keeps the queue, cache and sessions in Postgres too (there's no Redis):
        - [ ] `MAINTENANCE_MODE=on` (with an optional `MAINTENANCE_MESSAGE`) in the app's environment, read at boot and checked before the flag. Changing it means recreating the app container, which takes seconds. `deploy.sh` recreates the app with it on before migrating, so the old code never serves a half-migrated schema, and brings everything up without it afterwards.
        - [ ] For a real database outage (a Postgres upgrade or restore), Traefik serves a static maintenance page whenever the app answers `503` or is down (its `errors` middleware), so people never see a raw gateway error.
    - [ ] Uploads during a database outage: the webhook does everything in its request (finds the document, checks the file, saves the result), so it fails while Postgres is down. The file stays in storage, and `CheckStaleUploads` completes it once the database is back, so nothing is lost; it only arrives a few minutes late. Record such uploads as completed by the check, during or after the window. See also queueing the webhook's work under Documents and uploads.
    - [ ] Background work while it's on: `CheckStaleUploads` pauses (otherwise uploads begun just before would be counted as missing and deleted after three checks); health-check alerts for a stuck queue or missing signed copies are held back; the ops group is told when maintenance starts and ends, and by whom. The upload webhook keeps accepting uploads and queue workers keep running, so nothing is lost or delayed.
    - [ ] Each window is kept in a `maintenance_windows` table: scheduled and actual start and end, scope (platform or organization), message, and who scheduled, started and ended it. That's the history of maintenance, shown on the platform page.
    - [ ] Whatever happens during a window is recorded against it (`maintenance_window_id`): uploads completed by the webhook, signatures uploaded, and notifications delivered. Platform admins can list what arrived during each window, and the ops message at its end says how many.
    - [ ] Maintenance mode doesn't apply to the upload webhook (it's in the Api group; the maintenance middleware sits on the Web group), so uploads keep arriving as decided above; a test keeps it that way. Switching maintenance off drains the upload spool straight away (see Documents and uploads).
    - [ ] The health route that uptime checks and Traefik use stays up, so the container isn't marked unhealthy and restarted mid-maintenance.
    - [ ] Tests: the banner appears ahead and the switch happens at the start; non-admins get the `503` page and admins pass through; the bypass link works only while it's on; the read-only phase refuses writes; the fallback key works without the database; stalled uploads aren't counted while it's on.

- [ ] Clean up orphaned files: `storage:audit` only reports files with no document (a signed copy whose save failed, a crash between upload and commit). Add a `--clean` that deletes those older than a day, and run it from the daily task.
- [ ] Document shared-service deployment (shared app and database, tenant hostnames, optional IP allowlists) separately from dedicated per-customer instances.
- [ ] Backup and restore, migration, retention, support and security-update policy for hosted and dedicated deployments.

## Someday

Ideas for making Paperless fit real internal approval processes. Probably most valuable first: templates, delegation, reminders and escalation, single sign-on, and document versioning.

### Workflow templates and dynamic approvers

- [ ] **Workflow templates.** An organization defines named templates ("Purchase approval", "Policy review"): ordered levels, who approves at each, and a saved box layout. Starting a workflow picks a template, previews it against the document, and allows permitted edits before starting.
    - [ ] Tenant-owned and soft-deleted. A workflow keeps a snapshot of the template version it came from: editing a template changes only future workflows, never running or finished ones. Decide whether template edits themselves need approval.
    - [ ] Box layouts in the normalized page coordinates fields already use; check the document's page count against the layout, and decide how a layout fits documents of other lengths.
    - [ ] Refuse to start from an invalid template: an inactive role or deleted group, or a level that resolves to nobody.
    - [ ] Log template creation, edits, activation and use.
    - [ ] MVP: ordered levels, approvers as users, roles or groups, and a saved layout. Conditions and dynamic approvers come after.
- [ ] **Dynamic approvers.** Each level's approvers are a typed rule, never a script or expression language: `All(..)` / `Any(..)` groups of `User`, `Role`, `Group`, `DocumentOwner` and `TenantPermission`, later department, manager and custom attributes.
    - [ ] Rules resolve to people when the workflow is created and the result is stored, so later changes to roles, groups or members don't alter a running workflow. Record which rule produced each participant.
    - [ ] Resolution deduplicates, refuses disabled accounts and non-members, and refuses an empty level; decide whether one person may appear in several levels.
    - [ ] Keep resolving approvers separate from guards that decide whether a workflow may start, advance or be recalled.
- [ ] Conditional levels: a level that applies only when a condition holds (amount, department, document type).
- [ ] Department or group-based routing, building on the dynamic approvers and on department-head access (see Access control).
- [ ] Document templates: reusable documents to start from.

### Running approvals

- [ ] Delegation, out-of-office and fallback approvers: someone hands their pending signatures to another member for a period, with the audit log showing who signed for whom.
- [ ] Reminders and escalation: remind signatories after a set time, then escalate to a fallback or the creator.
- [ ] Deadlines and SLA indicators on workflows and lists.
- [ ] Attachments on workflows, alongside comments (see Workflows).
- [ ] Bulk actions on documents and workflows.
- [ ] External or guest signatories, with careful identity checks and access limited to their one document.
- [ ] More field types, advanced recall rules (design §14).

### Documents

- [ ] Seal signed copies with a certificate-based digital signature (PAdES), the organization's or the platform's, so any PDF reader shows tampering, and the step towards advanced electronic signatures (see the README's "Signature type").
- [ ] Document versioning and supersession: a new version of an approved document, linked to the one it replaces.
- [ ] Retention and legal-hold policies: how long documents and their history are kept, and holds that stop deletion.
- [ ] Search across documents, workflows and audit history.

### Reporting and integration

- [ ] CSV exports and reports.
- [ ] Saved filters and dashboard views.
- [ ] Immutable audit export, with a signed summary.
- [ ] Webhooks and an API for integrations.

### Organizations and accounts

- [ ] Single sign-on (SAML, OIDC) and SCIM provisioning for larger organizations.
- [ ] Organization branding beyond the logo, and its own landing page.
- [ ] More per-organization settings: sign-in, notifications, PDF size limits and storage, building on `tenant_configs` and the Sign-in features.

### Quality and operations

- [ ] Mobile-friendly review and signing.
- [ ] Accessibility review, including keyboard-only and screen-reader use of the whole approval flow.
- [ ] Scheduled backup verification (restore a backup somewhere and check it), and an operational health page for platform admins.
