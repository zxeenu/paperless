# Paperless — Roadmap

Open work only. What's already built, and how it works, is in [`docs/features.md`](docs/features.md). The workflow design (schema, lifecycle, eligibility) is in [`docs/workflow-design.md`](docs/workflow-design.md), and the plan for running workflow actions as jobs with live updates is in [`docs/workflow-actions.md`](docs/workflow-actions.md). "Design §N" refers to sections of the workflow design.

When an item is finished, delete it here and describe it in `docs/features.md` (the `updating-roadmap` skill has the steps).

This file is near-term work. The security and compliance backlog, and ideas for someday, are in [`docs/backlog.md`](docs/backlog.md); an item moves here when it's next.

## Next up

- [ ] **A rehearsed restore** (the next item under Before a pilot), which every deployment option relies on. Then the rest of Before a pilot, then Deployment options.

## Before a pilot

What a first real organization needs before it relies on Paperless, ahead of broader features. Most of it is tracked in its own section; this is the gate.

- [ ] **A rehearsed restore.** Encrypted, off-server backups of Postgres and the bucket, and a restore rehearsed end to end on a separate machine, timed, with the steps written down (see Backups in `docs/backlog.md`).
- [ ] **Explicit audit and export behaviour:** what an organization can export about a workflow and its documents, in what format, and how someone outside Paperless checks it (an immutable audit export with a signed summary; see Audit evidence).
- [ ] **Clear electronic-signature limits,** written for the organization: what a Paperless signature proves and what it doesn't, that it's an electronic signature (a record of an authenticated person's decision, with an audit trail and a hashed copy) and not a certificate-based digital signature (PAdES, in `docs/backlog.md`), and where that difference matters legally.
- [ ] **An independent security review** of the app and a deployment, starting from the threat model (`docs/security.md`), with findings tracked here and the fixes released before the pilot starts.

## Deployment options

The landing page and README offer three ways to run Paperless: our shared instance, a dedicated instance we host, and on premises. The shared instance runs today. This is what the other two, and the promises made for all three, still need. Backups and the rehearsed restore are under Before a pilot.

- [ ] **Move an organization between instances.** The landing page says organizations can move later. Export one organization's rows (members and their accounts, roles, groups, folders, documents, workflows and their audit logs, settings) and its files from a shared instance, and import them into a dedicated or on-premises one, keeping ids, hashes and audit history so signed copies still check out.
    - [ ] `organization:export` writes an archive (rows as JSON, files, a manifest with SHA-256 for each), `organization:import` checks the manifest and loads it in one transaction, refusing clashes (a domain or a user email already there with a different id).
    - [ ] Users in several organizations: decide how a shared account is split when only one of its organizations moves.
    - [ ] After a move, the old instance keeps the organization switched off (not deleted) until the customer confirms, then deletes it with the data-deletion rules.
    - [ ] Tests: export and import round-trip an organization with a finished workflow, its signed copy still matches its recorded hash, and nothing from another organization is in the archive.
- [ ] **Stand up a dedicated instance.** A written, repeatable setup for one customer's own Paperless: its domain and TLS, database, bucket, Reverb, mail and Telegram settings, ops alerts to us, and the first organization and admin (`organization:create`). One script or runbook, used for every dedicated customer, with what differs per customer listed in one place.
    - [ ] Decide whether a dedicated instance runs with the platform-only features off (no registration, a single organization) and enforce it with a setting.
    - [ ] Our updates reach every dedicated instance: a list of them, and a deploy that updates each in turn with a check after.
- [ ] **An on-premises install pack.** What a customer's team needs to run Paperless themselves: the release image, a Compose file (app, worker, scheduler, Reverb, Postgres, RustFS or their own S3), every setting they must provide (with which are secrets), and how to upgrade, back up and restore.
    - [ ] Ops alerts and the heartbeat go to their own Telegram or email, not ours; decide whether they may send us an anonymous heartbeat with the version.
    - [ ] A licence check, or none: decide how on-premises use is licensed.
    - [ ] Tested by installing from the pack alone on a clean machine.
- [ ] **Semantic versioning.** On-premises customers upgrade by version, so releases are numbered `MAJOR.MINOR.PATCH`: a patch for fixes, a minor version for new features, a major one for changes people must act on (a removed feature, a changed sign-in, a migration that needs work). Today releases are dated tags (`deploy-2026-12-09`) and `Cargo.toml` stays at `0.1.0`.
    - [ ] `Cargo.toml`'s `version` is the app's version; a release bumps it and tags the commit `v1.4.0`. `publish.yml` builds from `v*` tags (images tagged `1.4.0`, `1.4` and `latest`), and `deploy.sh` takes a version instead of a date. Decide whether to keep `deploy-*` tags working during the switch.
    - [ ] The version is shown in the sidebar footer (linking to the changelog), in the ops heartbeat and alerts, and on the platform's health page; read from `env!("CARGO_PKG_VERSION")`, so it always matches the running binary.
    - [ ] Stay below `1.0.0` until going live; `1.0.0` marks the first real release (and the point migrations become forward-only).
- [ ] **Support and security-update policy per option:** how fast security fixes reach the shared and dedicated instances, how on-premises customers learn of them and upgrade, what support covers in each, how long data is kept after a customer leaves, and the recovery point and time we commit to for hosted options (backups are in `docs/backlog.md`).
- [ ] Document the shared instance's setup (shared app and database, tenant hostnames, optional IP allowlists) beside the dedicated and on-premises ones.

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

## Workflows

- [ ] **Encrypt the signed copy.** A per-workflow toggle, "Encrypt the signed copy", offered only in organizations where a platform admin switched on the `encrypted_signed_copies` flag (`Tenant`-scoped). Kept on the workflow (`document_workflows.encrypt_signed_copy`, in its create migration while not live), set while it's a draft and fixed once it starts; `signing::sign` and the Retry button honour it.
    - [ ] `signing::sign` encrypts the finished copy with AES-256 through lopdf (`Document::encrypt`, already a dependency), after the audit-trail pages, so they're inside it. The copy's SHA-256 is of the encrypted file, so the verify page and downloads match it. Printing stays allowed, so people can always make an unencrypted copy with "Print to PDF".
    - [ ] Password policy, to decide: a random owner password nobody is given (the file opens freely, but compliant readers refuse edits; deters casual edits, doesn't stop them), or a password needed to open it too (random and shown once to the creator, or set per organization). Either way, never stored in plain text.
    - [ ] Tell people what it means before they choose it, in the workflow builder and again on the approvals page: an encrypted copy can't be uploaded to Paperless or put through another workflow; to use it again, print it to PDF and upload that.
    - [ ] The upload check already refuses password-protected PDFs ("is password-protected"); add the same hint there: "If this is an encrypted signed copy, print it to PDF and upload that."
    - [ ] The audit log records that the copy was encrypted (`workflow.signed_document_created` metadata), and the approvals page and workflow properties show it.
    - [ ] Tests: the copy is encrypted only when the toggle is on and the organization allows it; it still opens and prints; uploading it is refused with the hint; the toggle can't change once the workflow starts.
- [ ] More races in `laravel dev:workflow-races`: a recall approved while it's withdrawn, a signed-copy retry while the queued one runs, box placement while the draft starts, and a draft edit while it starts. (Covered now: duplicate and simultaneous approvals, approval and rejection, approval and recall, two recalls, two starts, two creates, discard and start, removing a signatory while they or another approve, and removing both of a level's signatories.)
- [ ] Workflow comments (design §7): owners and eligible participants, separate from rejection reasons, with a notification type.
- [ ] Document deactivation (tenant) and deletion (platform), including what happens to an ongoing workflow (design §2).
- [ ] Named guards for active level and active participant membership (`ensure_can_approve` and the like), used by decisions and participant changes (design §16).
- [ ] Notification types for level activated (to the creator) and comments.
- [ ] Decide whether drafts expire, and how long they're kept (design §13.8).

## Documents and uploads

- [ ] **Decide: an HMAC tag on each upload** (optional, extra to the webhook secret, not instead of it). At upload start Paperless signs the upload's claims (tenant, document id, storage key, expiry) with its own key, kept server-side and separate from the webhook secret (`UPLOAD_SIGNING_KEY`), and the presigned `PUT` requires it as object metadata (`x-amz-meta-paperless-tag`). `FinishUpload` reads the object's metadata and refuses an object whose tag is missing or doesn't match its document, before reading the file.
    - What it adds: proof that an object in `documents/` is one Paperless authorized, with these claims. The key-to-record lookup already gives most of that (an object with no matching `pending` document is ignored), so it's worth it only if something else can write to the bucket.
    - What it doesn't do: the tag is visible, so it's evidence, not a secret. It doesn't authenticate the webhook, and it doesn't prove the contents. The file checks and Paperless's own SHA-256 stay. A tag over the claims doesn't stop the body being replaced while the presigned URL is still valid; binding a digest would, but the browser would have to hash the file before asking for the URL.
    - Blocked on the framework: `storage::temporary_upload_url(path, expiry)` takes no headers to sign, and `storage::metadata` returns only size, MIME type and modification time, not `x-amz-meta-*`. It needs signed custom headers on presigned uploads and user metadata on `HEAD` in laravel-rust, or a direct S3 call. Also check that RustFS enforces a signed `x-amz-meta-*` header on presigned `PUT`s (a request without it, or with a different value, must be refused).
- [ ] **The download log, what's left:** why each person was allowed (uploader, a folder and whose, `documents.download_any`, a workflow they sign in), recorded with each entry; the signed copy's downloads in the workflow's audit view; a person can see their own; an organization setting to stop logging opens (`documents.record_access`, which platform rules can lock on), with signed-copy downloads always logged; retention like other logs with IP addresses (Privacy, in `docs/backlog.md`), and included in the person's data export.
- [ ] **Verify a signed PDF.** A public page where anyone drops a PDF (or pastes its SHA-256) and is told whether it matches a signed copy or original Paperless recorded, and only that: "This is the signed copy of a document approved on …", with no names, organization or contents unless they're signed in and allowed to see it. Hashed in the browser, so the file never leaves their machine. Rate limited.
- [ ] **Upload events survive a database outage.** The webhook queues a `FinishUpload` job per file (see `docs/features.md`), but the queue is in Postgres too, so while the database is down dispatching fails and the webhook answers `500`; the spool below covers that.
    - **Found (2026-12-10, local `rustfs/rustfs:latest`):** RustFS retries a webhook that answers `500`. A test upload outside `documents/` was posted, refused three times, and retried every 5 seconds until the fourth post succeeded (18:36:23, :28, :33, then `200` at :38). Before sending it probes the endpoint with `HEAD`.
    - [ ] Still to find out: how many retries before it gives up and whether the interval grows (fail for longer, say 10 minutes); whether events are held while the app is down and delivered once it's back; whether they survive a RustFS restart (the queue directory suggests so); and whether production's pinned `rustfs/rustfs:1.0.7` behaves the same as local `latest`.
    - [ ] **Spool upload events when the database is down,** so there are two ways back. When the webhook can't reach the database, it writes each `documents/` event to the spool bucket (`webhooks/<sha256 of the object key>.json`) and answers `500`. Then either RustFS's retry delivers the event once the app is back, or the spool is drained: by a scheduled job once the database answers again, or by hand with `uploads:drain-spool`. `uploads::finish` skips completed documents, so whichever comes second does nothing; the spool file is deleted once its document is complete.
        - [ ] The key is derived from the object key, so RustFS's retries during the outage (every 5 seconds per pending upload) find the spool file already there and only answer `500`, instead of writing it again or piling up copies.
        - [ ] Spool files go to their own bucket (`AWS_SPOOL_BUCKET`, say `paperless-spool`, created by `setup`) with no notification configured, so writing one never calls the app: no stampede of events between storage and the server while it's struggling. Today every object created anywhere in the main bucket fires the webhook.
        - [ ] Also limit the main bucket's notification to `documents/` in `setup` (an S3 key filter): uploads, signatures and logos all live under `documents/<organization>/`, and nothing else should call the app. Check that RustFS honours notification filter rules; events outside `documents/` are still answered `200` without touching the database, in case one gets through.
        - [ ] `CheckStaleUploads` stays the last backstop, for an event lost on both paths.
        - [ ] Only a database outage answers `500`. Any other failure (a bug, a file that won't read) answers `200`, logs it and alerts ops, leaving `CheckStaleUploads` to settle the upload: RustFS retries a `500` every 5 seconds and hasn't been seen to give up, so a permanent error would otherwise repeat forever. Queueing the work already gets this: the webhook answers `202` once the job is queued, and the job has its own retry limit.
        - [ ] Notice a stuck drain: an ops alert when spool files are older than 30 minutes, and `storage:audit` covers the spool bucket.
        - [ ] Draining runs from the scheduler, which can only run once the database is back (its single-runner lock is in the database too), and as soon as maintenance mode is switched off, so uploads from the window arrive without waiting for the next scheduled run.
        - [ ] Check how RustFS probes the real app: it sends `HEAD` before posting, and the app likely answers `405` on the webhook route. Find out whether that marks the app offline (events held in RustFS's queue instead of sent); if so, answer `HEAD` with `200`.
        - [ ] Signatures are uploaded under `documents/` and finished by the same webhook, so the spool covers them; test with a signature as well as a PDF.
        - [ ] Tests: with the database unreachable, the webhook spools and answers `500`; draining completes the upload and deletes the file; a later retry of the same event changes nothing; writing to the spool bucket calls no webhook; an event outside `documents/` is answered `200` without the database.

## Notification channels

- [ ] **WhatsApp as a notification channel,** alongside in-app, email and Telegram, through Meta's WhatsApp Business Platform (Cloud API). Built like Telegram: a platform switch (`whatsapp`), each organization opting in (`whatsapp_notifications`), members connecting their own number, and the usual per-notification settings and `notification_deliveries` records.
    - [ ] Unlike Telegram, a business can only start a conversation with a message template Meta has approved. Each `NotificationType` needs its template, with the organization, title and link as parameters, and a type without one can't use WhatsApp.
    - [ ] Connecting: the member enters their number (E.164), Paperless sends a one-time code by template, and they enter it under Settings → WhatsApp. That records their opt-in, which WhatsApp requires; store the number, when it was verified, and when they opted out.
    - [ ] Messages are queued (`SendWhatsAppNotification`) and recorded like every channel (see Reliable communication), with Meta's delivery and failure statuses taken from its webhook.
    - [ ] Messages cost money per template message, unlike the other channels: decide who pays, and whether `tenant_configs` limits them per organization.
    - [ ] Setup: a Meta business account, a verified sender number and templates per environment; add a `whatsapp:setup` command like `telegram:setup`, and ops alerts when sending fails.
- [ ] **SMS as a notification channel,** once there's a reason, through the framework's SMS support (its `log` sender works the same way for development). Same shape as WhatsApp: platform switch, organization opt-in, a number verified by one-time code, queued and recorded deliveries. Messages cost money here too, so the same question of who pays applies; one verified number could serve both channels.

## Data integrity

- [ ] **More scripts in the signed PDF.** Latin, Greek, Cyrillic and Thaana print (see Signing in `docs/features.md`); others, such as Chinese, Arabic or Devanagari, still print as `?`. Add a font for each script organizations need (`src/signing/fonts.rs`), with a licence that allows embedding.
- [ ] Decide whether status transitions (workflow, level, participant) are enforced by a database trigger, like `require_version_increments`, or left to the conditional updates (see Foundation in `docs/features.md`).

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

- [ ] **Passkeys (WebAuthn)** as a second kind of factor beside the authenticator app (see Two-factor sign-in under Users and accounts in `docs/features.md`): registering and naming keys under Settings → Security, signing in with one at the challenge, removing them, and what an admin's reset clears.
- [ ] **Required email domains per organization.** A platform-admin setting listing the email domains an organization's members must use (for example `acme.com`), or none for any address. Platform admins are exempt.
    - [ ] Enforce it wherever someone joins or changes email: adding members (`users.manage`), adding to an organization on the platform, the first admin when creating one, and editing a member's email (on the organization's Users page and the platform's All users page).
    - [ ] Existing members whose email is outside the domains stay members, but can't sign in until an admin changes their email to match. Their sign-in fails after the password is checked, with a message to contact their organization's admin, so it reveals nothing to anyone without the password. Turning the rule on or adding domains isn't refused because of them.
    - [ ] The Users page marks those members and can filter to them (beside the existing `can` and `impersonation_refusal` facts on each member).
    - [ ] While any remain, the organization has an alert naming how many, linking to the filtered Users page (see organization alerts below). It clears itself once none are left.

## Organizations and platform

- [ ] **Export and delete a person's data** (GDPR). A member, or an admin for them, downloads everything Paperless holds about them (account, memberships, uploads, signatures, decisions, notifications, logs). Deleting an account anonymizes it rather than erasing history: their name and email in audit entries, participations and the user log are replaced, signed copies stay as they were signed, and their own uploads follow the organization's retention rules.
- [ ] **Time zones, what's left.** Times show in each person's timezone across the app (see Organization administration in `docs/features.md`). Still to do: hovering a time on evidence pages (audit history, approvals, download logs) shows it in UTC too; platform admins set an organization's timezone (they start on UTC); and any email or Telegram message that gives a time writes it in the recipient's timezone, naming the zone (none do yet).
- [ ] **Organization alerts, what's left.** They're worked out on each load and shown on `/organization` to those who can fix them (see Organization administration in `docs/features.md`); the first is workflows waiting on someone who can't sign. Still to do:
    - [ ] Show them in the app's announcement banner too (see Deployment and operations), so admins see them without opening `/organization`.
    - [ ] Members whose email breaks the required email domains (see Sign-in), for `users.manage`.
    - [ ] Decide whether the alerts also reach those admins as a notification (in-app, email, Telegram) when one first appears, through `notifications::notify` and its usual settings.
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

- [ ] **Enforce the Content-Security-Policy.** It goes out report-only (`CSP_MODE=report`); after a deploy, use every page (sign-in, upload, the PDF viewer and signature placement, signing, live updates), fix what the ops group is alerted to (each kind is in `csp_violations`), then set `CSP_MODE=enforce` in production. Real AWS S3 (no `AWS_ENDPOINT_URL_S3`) would need its bucket origin added to the policy.
- [ ] **Changelog in the app.** A "What's new" item in the sidebar opens `/changelog`, showing `resources/changelog/whats-new.md` (what people using the app notice, in plain words), so people learn what changed in words written for them, not commit messages. `CHANGELOG.md` holds every change for developers and operators; both files exist and are kept by the `updating-roadmap` skill.
    - [ ] Platform admins also get a "Technical changes" tab on the page showing `CHANGELOG.md`, for operations and platform settings.
    - [ ] Both compiled into the binary (`include_str!`), so the page always matches the deployed version. Rendered to HTML on the server from Markdown, with raw HTML in them escaped, and styled with the app's typography.
    - [ ] A "new" dot on the sidebar item until someone opens the page after a release that added to `whats-new.md`: store the last version each person has seen (`users.changelog_seen_version`), compare it with the newest version in the file.
    - [ ] Optionally, a release posts an announcement banner ("Paperless 1.4 is out: see what's new") for a few days, using the announcement banners below.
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
- [ ] **Capacity checks and alerts: bucket, database and server storage.** The ops health check (`ops::check_health`) alerts on failed jobs, a stuck queue and missing signed copies; nothing watches space, so a full disk shows up as failed uploads or a database that stops writing.
    - [ ] **Bucket:** used space and object count from RustFS (its admin API or Prometheus metrics; S3 itself has no free-space call), and free space on its drives. Alert at 80% and again at 90% full. The heartbeat shows used, free and the growth over the last week, with a rough "full in N days" at that rate.
    - [ ] **Database:** size (`pg_database_size`), the largest tables (`pg_total_relation_size`: documents, audit logs, notification deliveries, jobs and failed jobs, sessions), and free space on Postgres's volume, which SQL can't see, so it comes from the host (below). Also table bloat and connections in use against `max_connections`. Alert on thresholds and on sudden growth (a table doubling in a day suggests a loop).
    - [ ] **Server:** free space on each host's disks (the app's logs and temporary files, Docker's images and volumes), memory and load. Either a small `node_exporter` beside the stack, read by the health check, or the app reading its own filesystem (`statvfs`) for what it can see. Docker's build cache and old images are a common cause; document pruning them, or schedule it.
    - [ ] **Thresholds are platform settings** (`PlatformConfigKey`: warn and critical percentages, growth limits), each alert repeating no more than its cooldown, and clearing with an "OK again" message once back under.
    - [ ] A platform page (the operational health page, in `docs/backlog.md`) showing the same numbers, with when each was last checked.
    - [ ] Tests, with fake readings: crossing 80% alerts once and not again within the cooldown, crossing 90% alerts again, dropping back sends one "OK again"; an unreachable RustFS admin API alerts as unknown rather than as fine.
- [ ] **Dead-letter handling for failed jobs.** The framework already moves a job that ran out of retries into `failed_jobs`. The ops health check alerts with a count ("N job(s) failed in the last hour"), and the heartbeat shows one. Beyond that, a failed job sits there until someone runs `queue:failed` on the server. Only `FinishUpload` and the signing listener have a `failed` hook, and nothing ever prunes the table.
    - [ ] **A Failed jobs page** for platform admins (`/platform/jobs`). Failed jobs are grouped by job and error, with first and last failure, attempts, the organization and record it was about (worked out from the payload), and the error. Actions: Retry, Retry all like this, Dismiss (`queue:forget`). Each action is recorded with who did it and when, so a retry or dismissal can be traced. Retrying waits for confirmation and isn't offered for jobs marked unsafe to retry (below).
    - [ ] **Every job says what failing means.** Each job gets a `failed` hook that leaves the record in a settled state and tells whoever must act: the uploader for an upload, a `failed` delivery for a notification (see Reliable communication), and the workflow's owner and ops for a signed copy that couldn't be made. A test lists every `#[job]` and fails for one without a hook.
    - [ ] **Retries must be safe.** Before Retry is offered for a job, it's idempotent: running it again after a partial run, or after a later success, changes nothing (`uploads::finish` already skips completed documents). Jobs that aren't are marked so (`retry_safe = false` in their definition), and the page explains why instead.
    - [ ] **Don't retry what can't succeed.** Terminal errors (a record that's gone, a file that isn't a PDF) fail at once with no backoff; only infrastructure errors retry. This builds on the typed error split under Async workflow actions. A job whose record was deleted ends as `MissingModels` rather than failed; count those in the heartbeat instead of alerting.
    - [ ] **Alerts that say what broke:** per job and error, with the first line of the error and a link to the page, instead of one count. Repeats of the same failure are grouped (cooldown per job and error, not one global key). Alert separately when `failed_jobs` keeps growing: more than N unresolved, or any older than a day.
    - [ ] **Jobs that can't be read.** After a deploy renames a job or changes its fields, queued and failed payloads from the old version can't be deserialized. Keep the old name readable for one release (or drain the queue before deploying, in the deploy steps), and show such entries on the page as "from an older version", with Dismiss only.
    - [ ] **Retention and privacy.** Payloads and errors can hold emails, filenames and document ids. The page is platform-admin only, redacts emails and tokens when showing payloads, and the scheduler prunes failed jobs older than 30 days (`queue:flush --hours=720`), after the alerts have had their say.
    - [ ] Tests: a job that runs out of retries lands on the page with its organization; Retry pushes it back and it succeeds once; retrying a completed upload changes nothing; a terminal error doesn't retry; Dismiss removes it and is recorded; the prune keeps recent failures.

- [ ] **Run several app instances behind the load balancer.** Sessions, the cache (rate limits, `Lockable` and `LockModel` locks, `on_one_runner`) and the queue already live in Postgres (`SESSION_DRIVER`, `CACHE_STORE`, `QUEUE_CONNECTION` are `database`), and production already runs `queue`, `scheduler` and `reverb` as their own containers, so no request state is kept in one process. Untested with more than one instance. In order:
    - [ ] Load test first (many sign-ins, page loads and decisions at once) to see whether the app or Postgres runs out first, and whether more instances help at all.
    - [ ] Run two `app` instances (Compose `deploy.replicas`, or several hosts) on Postgres, with Traefik balancing between them: sign in on one and act on the other, and run `dev:workflow-races` against both. Migrations run once per deploy in `deploy.sh`, not once per instance. Check nothing writes to the container's own disk.
    - [ ] Only if the load test shows Postgres struggling: move the cache, locks and rate limits to Redis (`CACHE_STORE=redis`; the `redis` feature is already on), then sessions (`SESSION_DRIVER=redis`) if their reads show up too. Keep the queue in Postgres, so jobs survive restarts and can be enqueued in the same transaction as the change that caused them. Adding Redis means revisiting Scheduled maintenance, which assumes there's none.
    - [ ] Reverb: one instance is fine; several need its Redis scaling so a broadcast reaches every connection, and would make moving the cache to Redis nearly free.
    - [ ] Optionally a local Compose profile that runs the queue worker and scheduler on their own, like production.
- [ ] Clean up orphaned files: `storage:audit` only reports files with no document (a signed copy whose save failed, a crash between upload and commit). Add a `--clean` that deletes those older than a day, and run it from the daily task.
