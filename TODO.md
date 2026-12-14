# Paperless — Roadmap

Open work only. What's already built, and how it works, is in [`docs/features.md`](docs/features.md). The workflow design (schema, lifecycle, eligibility) is in [`docs/workflow-design.md`](docs/workflow-design.md), and the plan for running workflow actions as jobs with live updates is in [`docs/workflow-actions.md`](docs/workflow-actions.md). "Design §N" refers to sections of the workflow design.

When an item is finished, delete it here and describe it in `docs/features.md` (the `updating-roadmap` skill has the steps).

This file is near-term work. The security and compliance backlog, and ideas for someday, are in [`docs/backlog.md`](docs/backlog.md); an item moves here when it's next.

## Next up

- [ ] **Tighten `app_user`, the part that doesn't wait for soft deletes** (under Deployment and operations): its timeouts and connection limit, the grants check, and only `SELECT` and `INSERT` on the audit tables. It builds on the database users that just landed.
- [ ] **One reset: Postgres 19, tenant-first object keys, invitations with no account until they're accepted, and the `infra/` split** (the first three under Before a pilot → Must have to start, the split under Deployment and operations), together and ahead of the restore rehearsal, since each changes what a restore touches: the Postgres version, the bucket's layout, the schema and the scripts' paths. Invitations go in the reset because they add a table and change how `users` rows are made, which while nothing is live is an edit to the create migrations.
- [ ] **Rehearse the restore locally against a fake R2** (the first step of A rehearsed restore), which needs neither the bucket nor a second machine.
- [ ] **Then the real thing:** the R2 bucket and token, the server and the staging instance, and the rehearsal on a separate machine. Then the rest of Must have to start, then shared-instance operations.

## Before a pilot

What a first real organization needs before it relies on Paperless, ahead of broader features. Most of it is tracked in its own section; this is the gate. Only "Must have to start" blocks the pilot; "Should have during the pilot" can land while it runs.

The security work goes in this order: the scanners green, then the gaps already found (active content in PDFs, oversized files), then the `security-review` skill, and last the independent review. Strix and OWASP ASVS follow during the pilot.

### Must have to start

- [ ] **A server.** Production has nowhere to run yet:
    - [ ] Provision a VPS: Hetzner in Singapore, or Vultr or DigitalOcean in India. At least 4 GB of RAM, 8 GB to be comfortable (ClamAV alone takes about 1–1.5 GB).
    - [ ] A disk more than twice the expected document storage, since the backup's staging area holds a full copy of the bucket.
    - [ ] Firewall rules at the provider, not only ufw, which Docker bypasses (`infra/production/README.md`, "Server firewall").
    - [ ] Turn on the provider's snapshots.
- [ ] **A staging instance,** with test organizations and accounts only: a second, smaller copy of production (its own server, or its own Compose projects, database and bucket on the same one). For checking a release before production, rehearsing deploys and restores, and Strix's grey-box runs (below).
- [ ] **Postgres 19,** before the first deploy, while there's no production data to dump and restore. Production and local run 17 and CI runs 18, so this also ends the mismatch between CI and production.
    - [ ] `postgres:17-alpine` → `postgres:19-alpine` in `infra/docker-compose.yml`, `infra/production/database/docker-compose.yml` and `infra/production/backup/Dockerfile` (`pg_dump` must be at least the server's version); `postgres:18-alpine` → 19 in `.github/workflows/ci.yml`; and the references in `infra/production/README.md`.
    - [ ] Locally, reset the database volume (`docker compose down -v`), or dump and restore if the data matters.
    - [ ] Run the full test suite on Postgres 19, and check the logs for `md5` auth warnings (there should be none with `scram-sha-256`).
- [ ] **Tenant-first object keys,** done with the Postgres 19 reset, so nothing needs moving. Today files are under `documents/<tenant>/` and quarantine under `quarantine/documents/<tenant>/`; with everything of an organization under one prefix, its usage, export and deletion each read one place.
    - [ ] The new layout:
        - `tenants/<tenant>/documents/<id>`
        - `tenants/<tenant>/documents/signed/<uuid>.pdf`
        - `tenants/<tenant>/documents/signatures/<uuid>.png`
        - `tenants/<tenant>/documents/logos/<uuid>.<ext>`
        - `tenants/<tenant>/quarantine/<rest of the original key>`
    - [ ] `Document::storage_folder` and `Document::quarantine_key` (`src/models/document.rs`): the quarantine key swaps the prefix rather than prepending one, so it's never `tenants/x/quarantine/tenants/x/…`.
    - [ ] The webhook filter in `documents/upload_end_action.rs` (`key.starts_with("documents/")`) matches `tenants/<uuid>/documents/` exactly, so a move into quarantine never triggers it.
    - [ ] `storage:organize` (`src/maintenance.rs`, its `strip_prefix("documents/")`) only moved files from the old flat layout; delete it rather than update it, since the reset leaves nothing to move.
    - [ ] `Document::ensure_stored_in_its_folder`, `storage:audit` (lists `documents/`), the factory's `documents/<uuid>` keys and the tests that build keys (`documents/t/d` in `src/downloads.rs`, and others).
    - [ ] Docs naming the layout: Storage and the storage audit in `docs/features.md`, `storage:audit` in the README, and the bucket lifecycle rules in `docs/backlog.md`. A lifecycle rule filters on one prefix, so expiring quarantine per tenant (`tenants/*/quarantine/`) needs an object tag set when a file is quarantined.
    - [ ] Wipe the local RustFS volume along with Postgres's.
- [ ] **Invitations: no account until it's accepted,** so every `users` row is a real, activated account, done with the Postgres 19 reset: it adds a table and changes how `users` rows are made, which while nothing is live is an edit to the create migrations, not a new migration. Before the pilot, so real people never leave accounts that were created and never activated (moved from Organizations and platform). Today adding a new email (`users/store_action.rs`) asks the admin for the person's name, creates the `User` with a random password and the `TenantUser` at once, and emails a password-reset link to set a password.
    - [ ] A `user_creation_requests` table, in its own create migration: email, organization, the role to grant, `invited_by_user_id`, a hashed token, `expires_at`, status (`pending`, `accepted`, `expired`, `revoked`), `created_at`, `accepted_at`. No name: the person gives their own.
    - [ ] Inviting asks the admin for an email and a role only. A new email creates a request and emails a link to accept; no `User` or `TenantUser` yet. An email that already has an account joins at once, as today, with no request. Refused if an open request or a membership already exists for that email in the organization.
    - [ ] The accept page asks for the person's name and a password, the name validated as on registration. Accepting, in one transaction: create the `User` with that name, then the `TenantUser` and the role, mark the request `accepted`, and log `membership.added`. Share the code with the account creation in `registration/`.
    - [ ] Until it's accepted, an invitation is known by its email only: in the pending list, the logs and the invitation email's greeting.
    - [ ] If the email has an account by the time it's accepted, the link adds only the membership and role, never asks for a name and never sets that account's password: they keep their name and sign in as themselves instead.
    - [ ] Where `invitation.created` (and revoked) is logged: the user log needs a `user_id`, which an invitation doesn't have yet. Keep it on the request row, or in an organization-level log, and copy it into the user log on acceptance.
    - [ ] Kept direct, with no request: `user:create`, `platform:admin`, and the first admin when an organization is created.
    - [ ] Expiry and revoking, with expired and revoked links saying the same neutral thing. The accept page is public (`PagesForNoLayout`) and throttled.
    - [ ] Inviting again after a removal still works: an existing account just joins, and reactivating a removed member is unaffected.
    - [ ] An invitation can't be a workflow signatory or hold roles before it's accepted (there's no `user_id`); check nothing depends on that.
    - [ ] Optionally, pending invitations on the Users page, apart from members, with resend and revoke.
    - [ ] Tests: nothing is written to `users` or `tenant_users` until acceptance; a duplicate invitation is refused; accepting creates the account, membership and role together, with the name the person typed; inviting an existing account adds only the membership and keeps its name; an expired or revoked token can't be accepted; accepting for an email that has since got an account doesn't change its password or name.
- [ ] **A rehearsed restore.** Nightly encrypted backups and `restore.sh` exist (Backups and restoring in the README); what's left:
    - [ ] Rehearse locally first, against a fake R2, which needs neither the bucket nor a second machine:
        - [ ] A separate `fake-r2` Compose project running RustFS, with its own volume and keys, its port published so the backup container reaches it through `host.docker.internal` (on Linux: `extra_hosts: ["host.docker.internal:host-gateway"]` on `backup` in an override file, and bind to `172.17.0.1`). Port 9000 is free; the app's own RustFS is on 9002 and 9003.
        - [ ] Create the `paperless-backups` bucket in its console, and set `BACKUP_REPOSITORY=s3:http://host.docker.internal:9000/paperless-backups`.
        - [ ] `docker compose exec backup backup`, then `REHEARSAL=1 ./restore.sh <tag>`.
        - [ ] The failure path: with wrong keys, the ops group gets the Telegram alert. Only the daily loop in `schedule.sh` alerts, not `exec backup backup`, so set `BACKUP_HOUR` to the current hour and restart the container.
    - [ ] Create the Cloudflare R2 bucket and token, and set `BACKUP_*` in production's `.env` (README's steps).
    - [ ] Protect the backups from a compromised server, whose token can delete them: an R2 bucket lock, with retention that restic's prune can live with, or a second copy the server can't reach.
    - [ ] Rehearse on a separate machine with `REHEARSAL=1 ./restore.sh`, following the README's steps; record each step's time, and state the recovery point and time we commit to.
- [ ] **Clear electronic-signature limits,** written for the organization: what a Paperless signature proves and what it doesn't, that it's an electronic signature (a record of an authenticated person's decision, with an audit trail and a hashed copy) and not a certificate-based digital signature (PAdES, in `docs/backlog.md`), and where that difference matters legally.
- [ ] **Strip active content from PDFs.** `Document::pdf_refusal` only checks that a PDF parses, isn't encrypted and isn't empty, and ClamAV catches only known malware; neither removes active content. `signing::sign` loads the original with lopdf and saves it again (`save_to`), so whatever it carries reaches the signed copy, the evidence approvers and its recipients open. In the existing sandbox, on upload (or when building the signed copy), remove:
    - [ ] `/OpenAction` and `/AA` (actions run on opening the document or a page).
    - [ ] `/JavaScript` and `/JS`, including the `/Names` → `/JavaScript` tree.
    - [ ] `/Launch` actions.
    - [ ] `/EmbeddedFiles` and embedded file streams.
    - [ ] Decide what happens to `/URI` link annotations: keep them, flatten them to text, or drop them.
    - [ ] Check that `save_to` doesn't bring back a removed entry.
    - [ ] Tests: a PDF with each kind of active content is neutralised on upload, and none of it is in the signed copy.
    - [ ] Add it to "A hostile file" in `docs/security.md`.
- [ ] **The ops group hears about server errors.** The health check alerts on failed jobs, a stuck queue and missing signed copies, but a request that fails with a `500` (or a panic) tells nobody. Alert with the route, the organization and a reference that finds the request in the logs, grouped and rate limited through `ops::alert` so an outage sends one message, not hundreds.
- [ ] **Security scanners in CI,** deterministic and run on every build (dependency scanning moved from Security in `docs/backlog.md`). `cargo clippy --all-targets -- -D warnings` already runs and stays.
    - [ ] `cargo audit` (Rust advisories), `cargo deny` (advisories, licences, sources) and `npm audit` in `.github/workflows/ci.yml`, failing on high-severity findings with a documented way to accept one.
    - [ ] An image scan (Trivy or Grype) of the published image in `publish.yml`.
    - [ ] Static analysis with web-vulnerability rules: Semgrep, and/or GitHub CodeQL (free for this repository).
    - [ ] TLS and security headers on a deployment: testssl.sh or Mozilla Observatory, run after deploys rather than on every build.
- [ ] **A security audit with Claude's `security-review` skill,** before the independent review so it starts from a cleaner app. The skill reviews a branch's pending changes, so run it over the whole app area by area (sign-in and two-factor, tenant isolation, uploads and the webhook, workflows and signing, the platform and impersonation, notifications and Telegram, the frontend), each against the threat model in `docs/security.md`. Findings go here as items, fixed or recorded as accepted risks in `docs/security.md`.
- [ ] **An independent security review** (a human penetration test, the one thing no tool replaces) of the app and a deployment, starting from the threat model (`docs/security.md`), with findings tracked here and the fixes released before the pilot starts.

### Should have during the pilot

- [ ] **Explicit audit and export behaviour:** what an organization can export about a workflow and its documents, in what format, and how someone outside Paperless checks it (an immutable audit export with a signed summary; see Audit evidence). The whole-organization export is under Organizations and platform.
    - [ ] Decide who exports: organization admins (a new permission), platform admins, or both.
    - [ ] Decide how an outsider checks it wasn't altered: a summary signed with a Paperless key (and where that key lives), or a SHA-256 published alongside.
    - [ ] Decide the format: CSV or JSON of the audit entries, or a ZIP with the entries, the original and signed PDFs and the summary.
- [ ] **A runbook for every ops alert,** in `docs/runbook.md`: what each alert means, how to check it and what to do, plus deploy rollback, restore and what to do when the server or Postgres is down. Written so someone other than its author can follow it.
- [ ] **Signatory SLAs: reminders, escalation and deadlines** (pulled forward from `docs/backlog.md`, merging "Reminders and escalation" with "Deadlines and SLA indicators"). Sent through the notification outbox and its usual channels and settings, checked by a scheduler task. If the pilot needs something sooner, a first cut can only remind pending signatories after a set time.
    - [ ] **Behaviour:**
        - [ ] A time limit per level ("2 working days"), its clock starting when the level becomes active.
        - [ ] A reminder to the level's pending signatories before the deadline.
        - [ ] Once overdue: remind them again and notify the workflow's creator (optionally the organization's admins).
        - [ ] Escalation only notifies: it never approves or rejects for anyone.
        - [ ] Reassigning stays manual, by adding a signatory in someone's place and removing them (`workflow_signatories`).
    - [ ] **Working time:**
        - [ ] Count working days in the organization's timezone.
        - [ ] A weekend per organization (Friday and Saturday in the Maldives).
        - [ ] Public holidays later.
    - [ ] **Configuration:**
        - [ ] An organization default (a `ConfigKey`, so platform rules can set it too).
        - [ ] Adjustable per workflow while it's a draft, fixed once it starts, like the other draft-only settings.
        - [ ] Later, part of workflow templates ("Purchase approval: 1 day per level"; see After the pilot).
    - [ ] **Decide:**
        - [ ] Whether the clock pauses while a recall is pending.
        - [ ] When the reminder goes: a fixed time before (24 hours) or a share of the limit (at 75%).
        - [ ] Whether overdue reminders repeat, how often, and when they stop.
        - [ ] Who gets escalations: the creator only, the organization's admins, or a role they choose.
    - [ ] **Visibility:** "Due in 5h" and "Overdue by 1 day" on the approvals page, the same on the workflow lists and the dashboard, and filtering or sorting by overdue.
    - [ ] **Audit trail:** reminders sent, deadlines passed and escalations recorded in the workflow's audit log, and shown in the approvals history and the signed copy's audit trail.
    - [ ] **Tests:** the clock starts when the level activates, not the workflow; working-day maths across weekends and timezones; each reminder and escalation is sent once, however often the scheduler reruns; the limit can't change once the workflow has started; nothing is ever decided automatically.
- [ ] **Delegation and out-of-office** (pulled forward from `docs/backlog.md`): a member hands their pending signatures to another member for a period, with the audit log showing who signed for whom.
- [ ] **Contact us: messages to platform admins,** from the landing page and from inside the app, so organizations (and the pilot's people) have one place to reach us.
    - [ ] Signed in: a "Contact us" item in the sidebar opens a drawer with a subject and a description; the sender and their organization are filled in from the session. Not while impersonating (`forbid_impersonation`).
    - [ ] On the landing page (`Landing`, public): the same form plus name and email. Throttled per IP, with a honeypot field against bots; the reply goes to the email given, never trusted as an account.
    - [ ] Kept in a `contact_messages` table: organization and user when signed in (else the name and email given), subject, description (through `text::clean_line` and the multi-line cleaning), status (open, handled), who handled it and when. A `contact_messages` resource with a `store_action`, per the handler conventions.
    - [ ] Platform admins are told through a `NotificationType` (in-app and email, with the usual settings) and see every message on a platform page (`/platform/messages`), filterable by organization and status, where they mark one handled. Replies go by email at first; replying in the app can come later.
    - [ ] Personal data: messages are in the person's data export and follow the retention rules.
    - [ ] Tests: a member's message records their organization; a public message needs a name and email and is throttled; only platform admins see the page; an admin is notified once per message.
- [ ] **An AI pentest with Strix,** hunting logic flaws the scanners can't. Only against our own code and the staging instance (above), never the live server or real data.
    - [ ] Install it in its Docker sandbox (`pipx install strix-agent`, Python 3.12+, our own LLM key; the source goes to that provider).
    - [ ] White-box on the source first: `strix --target ./ --scan-mode quick`, then a standard scan.
    - [ ] Grey-box against staging with a throwaway test account: `strix -t ./ -t https://<staging host> --instruction "authenticated testing as …"`.
    - [ ] Check every finding against its proof of concept, since there will be false positives; real ones go here as items.
    - [ ] Budget the LLM cost: quick scans first, full runs on purpose.
    - [ ] Later, on pull requests in GitHub Actions, once we know how noisy it is.
- [ ] **Work through OWASP ASVS** against the threat model in `docs/security.md`, recording each requirement as met, a gap (an item here) or not applicable.

## Shared-instance operations

The shared hosted instance is the supported way to use Paperless. Backups and the rehearsed restore are under Before a pilot.

- [ ] **Support, security updates and data retention:** how quickly security fixes are deployed, what support covers, how long customer data is kept after an organization leaves (and the export it gets, under Organizations and platform), and the recovery point and time we commit to (backups are in `docs/backlog.md`).
- [ ] Document the shared instance's setup: shared app and database, tenant hostnames, optional IP allowlists, and the operational responsibilities we take on.

## After the pilot

Next once the pilot gate is passed, ahead of the rest of `docs/backlog.md`.

- [ ] **Workflow templates.** An organization defines named templates ("Purchase approval", "Policy review"): ordered levels, who approves at each, and a saved box layout. Starting a workflow picks a template, previews it against the document, and allows permitted edits before starting.
    - [ ] Tenant-owned and soft-deleted. A workflow keeps a snapshot of the template version it came from: editing a template changes only future workflows, never running or finished ones. Decide whether template edits themselves need approval.
    - [ ] Box layouts in the normalized page coordinates fields already use; check the document's page count against the layout, and decide how a layout fits documents of other lengths.
    - [ ] Refuse to start from an invalid template: an inactive role or deleted group, or a level that resolves to nobody.
    - [ ] Log template creation, edits, activation and use.
    - [ ] MVP: ordered levels, approvers as users, roles or groups, and a saved layout. Conditions and dynamic approvers come after.
- [ ] **Verify a signed PDF.** A public page where anyone drops a PDF (or pastes its SHA-256) and is told whether it matches a signed copy or original Paperless recorded, and only that: "This is the signed copy of a document approved on …", with no names, organization or contents unless they're signed in and allowed to see it. Hashed in the browser, so the file never leaves their machine. Rate limited.
- [ ] **Mobile-friendly review and signing,** on phone-sized screens: the document viewer, placing and drawing a signature, and the decision buttons.
- [ ] **Search across documents, workflows and audit history.**

## Plans and billing

- [ ] **Decide the plans:** what each limits per organization (seats, storage, documents uploaded per term) and what it costs. Kept in `tenant_configs` or a plan table.
- [ ] **Live storage usage, for limit checks.** Members, documents and workflows per month are counted the same way.
    - [ ] Index `documents (tenant_id) INCLUDE (size_bytes)` (`documents_tenant_size`), in the create migration while it isn't live (raw SQL if the schema builder can't say `INCLUDE`).
    - [ ] Check the limit at upload start with the live `SUM(size_bytes) WHERE tenant_id = $1`, leaving out unfinished uploads (`size_bytes IS NULL`).
    - [ ] Check again at finish, against the measured size, and refuse an upload over the limit there: the start check trusts the declared size, and concurrent starts can each pass and together go over it. Decide what happens to the refused file (deleted, the uploader told why), and test several concurrent uploads that each fit but together don't.
    - [ ] Decide whether soft-deleted documents count until they're purged, or are purged on a schedule.
    - [ ] Decide that quarantined files don't count towards an organization's usage (still tracked internally).
    - [ ] A running counter only if the indexed sum proves slow: updated in the same transaction as the change (`uploads::finish`, `signing::sign`, signature and logo uploads, purging), never in a separate job; retries stay safe through `uploads::finish`'s existing check for completed documents.
- [ ] **A nightly recount of storage per organization** (a scheduled job, kept apart from the backup at `BACKUP_HOUR`). Per organization, beside the bucket-wide checks under Capacity checks:
    - [ ] The database's total (the indexed sum) split by kind: documents, signed copies, signatures, logos, quarantine; and the bucket's (list `tenants/<id>/`, add up sizes).
    - [ ] A daily `tenant_storage_usage` snapshot: organization, date, database bytes, bucket bytes, file count, bytes per kind. If a running counter exists, reset it to the database's figure.
    - [ ] Alert the ops group when the two differ beyond a tolerance, listing the keys that differ (files with no row, rows with no file), reusing `storage:audit`. Leave out objects and rows from the last hour, which may be uploads in progress.
    - [ ] Later, as the bucket grows, compare with the bucket weekly and keep the database snapshot nightly.
    - [ ] The snapshots feed billing (monthly averages), trends and warnings as an organization nears its limit.
- [ ] **Enforce the limits per organization:** warn the organization's admins as they near one (an organization alert), then refuse new uploads or new members once it's reached, never what's already running.
- [ ] **Charge:** invoice by hand at first, through a payment provider later.

## Dhivehi interface

Behind an organization flag (`dhivehi_interface`, `Tenant`-scoped like `telegram_notifications`), after groundwork everyone gets.

- [ ] **Groundwork, for everyone and without the flag:**
    - [ ] Add react-i18next (or similar) and move every interface string in `resources/js/` into translation files, English only.
    - [ ] The same for emails, Telegram messages and notifications.
    - [ ] A missing translation falls back to English.
- [ ] **Behind the flag:**
    - [ ] A language setting per person, with an organization default, the way timezones work (their own choice, else the organization's).
    - [ ] With the flag off, Dhivehi isn't offered and any saved choice is ignored, so they see English.
    - [ ] Right-to-left layout through Mantine's `DirectionProvider`; check icons, spacing and tables.
    - [ ] Signature placement in right-to-left (`PdfSignaturePlacement.tsx`), the hardest part.
    - [ ] An interface font: Noto Sans Thaana (OFL), or Faruma once its permission is confirmed (signed PDFs already embed Faruma, and the README lists its licence as to check before going live).
- [ ] **Translation:**
    - [ ] A glossary of the key terms (approval, recall, audit trail, signatory, level…).
    - [ ] Reviewed by a native speaker familiar with official and government Dhivehi.
    - [ ] Emails and notifications translated too, not only the screens.
- [ ] **Checks and decisions:**
    - [ ] Mixed Dhivehi and English text (names, numbers) through the input cleaning: `text::clean_line` drops format characters, LRM and RLM among them, so check that doesn't scramble the order they display in.
    - [ ] Decide the language of the signed PDF's audit trail: English only, the interface language, or both. Kept separate from the interface setting.
    - [ ] Turn it on for one pilot organization first, and use their feedback to choose what to translate next.

## Reliable communication

Nothing that was committed should lose its message because a send failed. Email and Telegram notifications now go through an outbox (Notifications in `docs/features.md`): written `pending` with the change, sent by the relay and `SendNotification`, retried with backoff, `failed` once retries run out (with a Retry on the Notifications pages), at least once; channels that can't reach someone are recorded as skipped with the reason. What's left:

- [ ] **Bounced email is recorded.** Resend and SES report bounces and complaints by webhook; today a bounced email still counts as sent. Mark the delivery `failed` with the reason (it shows on the Notifications pages already), and tell organization admins when a member's address keeps bouncing.
    - [ ] Decide production's mail provider (Resend or SES) first: the webhook and how it's verified differ.
- [ ] **Broadcasts are hints.** The inbox and page data stay the source of truth: the bell's count and lists are rebuilt from the server on load and on socket reconnect, so a lost broadcast only delays an update (see also "Refetch on socket reconnect" under Async workflow actions).
- [ ] Decide whether account email outside notifications (password resets, registration codes, set-your-password links) needs the same record. They're queued, but leave nothing behind if the job fails; registration codes have no organization or user yet.

## Workflows

- [ ] **Encrypt the signed copy.** A per-workflow toggle, "Encrypt the signed copy", offered only in organizations where a platform admin switched on the `encrypted_signed_copies` flag (`Tenant`-scoped). Kept on the workflow (`document_workflows.encrypt_signed_copy`, in its create migration while not live), set while it's a draft and fixed once it starts; `signing::sign` and the Retry button honour it.
    - [ ] `signing::sign` encrypts the finished copy with AES-256 through lopdf (`Document::encrypt`, already a dependency), after the audit-trail pages, so they're inside it, and before any cryptographic signature (Cryptographic PDF signatures, below), since encrypting rewrites the file. The copy's SHA-256 is of the encrypted file, so the verify page and downloads match it. Printing stays allowed, so people can always make an unencrypted copy with "Print to PDF".
    - [ ] Password policy, to decide: a random owner password nobody is given (the file opens freely, but compliant readers refuse edits; deters casual edits, doesn't stop them), or a password needed to open it too (random and shown once to the creator, or set per organization). Either way, never stored in plain text.
    - [ ] Tell people what it means before they choose it, in the workflow builder and again on the approvals page: an encrypted copy can't be uploaded to Paperless or put through another workflow; to use it again, print it to PDF and upload that.
    - [ ] The upload check already refuses password-protected PDFs ("is password-protected"); add the same hint there: "If this is an encrypted signed copy, print it to PDF and upload that."
    - [ ] The audit log records that the copy was encrypted (`workflow.signed_document_created` metadata), and the approvals page and workflow properties show it.
    - [ ] Tests: the copy is encrypted only when the toggle is on and the organization allows it; it still opens and prints; uploading it is refused with the hint; the toggle can't change once the workflow starts.
- [ ] **Cryptographic PDF signatures through a replaceable signing provider.** Keep today's approval flow, identity confirmation, visible stamps and audit pages unchanged; once the finished copy is rendered, Paperless applies a standards-compatible PDF signature (PAdES/CMS) with a key it holds. Self-signed certificates to start, behind a provider boundary so a certificate from a trusted issuer (or a signing service) plugs in later without changing workflows or the audit trail. No change to what Paperless claims a signature is.
    - [ ] Decide whose key signs: one custodial key per signatory (a distinct signature per person, applied in level order) or one Paperless key attesting the finished copy. The provider boundary supports either; per signatory also needs a choice of per person or per membership, and what happens to a key when someone leaves or is anonymized (past signatures still verify, the key stops signing).
    - [ ] Choose the implementation: the RustCrypto `cms` crates and a hand-written lopdf incremental update, or an external signer. It must support several signatures, each added as an incremental update that leaves earlier ones valid.
    - [ ] Keys are encrypted at rest behind the key provider, never sent to the browser, with backup, rotation and revocation written down.
    - [ ] Order in `signing::sign`: render with audit pages, then encrypt if "Encrypt the signed copy" is on, then sign; encrypting rewrites the file, so it can't come after. The recorded SHA-256 and the verify page are of the file after the last signature.
    - [ ] The signed-copy Retry reuses existing keys and certificates; it never provisions new ones.
    - [ ] The audit log records the signatures (`workflow.signed_document_created` metadata: certificate fingerprints, signing order, when Paperless signed, distinct from the approval times).
    - [ ] Readers show a self-signed signature as "validity unknown": say so in the electronic-signature limits (Before a pilot). RFC 3161 timestamps (Audit evidence in `docs/backlog.md`) come through the same provider later.
    - [ ] Tests: every signature verifies independently; a changed PDF is detected; several signatories; encrypted and unencrypted copies; a retry and a signing failure leave the recorded approvals unchanged.
- [ ] More races in `laravel dev:workflow-races`: a recall approved while it's withdrawn, a signed-copy retry while the queued one runs, box placement while the draft starts, and a draft edit while it starts. (Covered now: duplicate and simultaneous approvals, approval and rejection, approval and recall, two recalls, two starts, two creates, discard and start, removing a signatory while they or another approve, and removing both of a level's signatories.)
- [ ] Run `laravel dev:workflow-races` in CI against the Postgres the tests already use (`.github/workflows/ci.yml`), so a locking regression fails the build rather than waiting for someone to run it.
- [ ] Workflow comments (design §7): owners and eligible participants, separate from rejection reasons, with a notification type.
- [ ] Document deactivation (tenant) and deletion (platform), including what happens to an ongoing workflow (design §2).
- [ ] Notification types for level activated (to the creator) and comments.
- [ ] Decide whether drafts expire, and how long they're kept (design §13.8).

## Documents and uploads

- [ ] **Oversized files are stored before they're refused.** The presigned `PUT` binds no content length, so a file of any size lands in the bucket, and `uploads::finish` refuses an oversized document only afterwards (it does delete the object, through `refuse`). Until then it fills RustFS's disk.
    - [ ] Cap the request body on Traefik's `storage` router (`s3.${DOMAIN}`, a buffering middleware's `maxRequestBodyBytes`), and on the bucket too if RustFS supports a limit. The cap is the largest of the upload limits, since one presigned host serves them all.
    - [ ] Signatures and logos have no byte limit at finish (`is_document` in `uploads::finish` checks documents only); give them one, below the documents' limit.
    - [ ] A test that a refused oversized upload leaves nothing in the bucket.
    - [ ] Alert the ops group when one member keeps uploading oversized files, as a sign of abuse.
    - [ ] Add it to "A hostile file" in `docs/security.md`, with the cost of storage abuse.
- [ ] **Decide: an HMAC tag on each upload** (optional, extra to the webhook secret, not instead of it). At upload start Paperless signs the upload's claims (tenant, document id, storage key, expiry) with its own key, kept server-side and separate from the webhook secret (`UPLOAD_SIGNING_KEY`), and the presigned `PUT` requires it as object metadata (`x-amz-meta-paperless-tag`). `FinishUpload` reads the object's metadata and refuses an object whose tag is missing or doesn't match its document, before reading the file.
    - What it adds: proof that an object in `documents/` is one Paperless authorized, with these claims. The key-to-record lookup already gives most of that (an object with no matching `pending` document is ignored), so it's worth it only if something else can write to the bucket.
    - What it doesn't do: the tag is visible, so it's evidence, not a secret. It doesn't authenticate the webhook, and it doesn't prove the contents. The file checks and Paperless's own SHA-256 stay. A tag over the claims doesn't stop the body being replaced while the presigned URL is still valid; binding a digest would, but the browser would have to hash the file before asking for the URL.
    - Blocked on the framework: `storage::temporary_upload_url(path, expiry)` takes no headers to sign, and `storage::metadata` returns only size, MIME type and modification time, not `x-amz-meta-*`. It needs signed custom headers on presigned uploads and user metadata on `HEAD` in laravel-rust, or a direct S3 call. Also check that RustFS enforces a signed `x-amz-meta-*` header on presigned `PUT`s (a request without it, or with a different value, must be refused).
- [ ] **The download log, what's left:** why each person was allowed (uploader, a folder and whose, `documents.download_any`, a workflow they sign in), recorded with each entry; the signed copy's downloads in the workflow's audit view; a person can see their own; an organization setting to stop logging opens (`documents.record_access`, which platform rules can lock on), with signed-copy downloads always logged; retention like other logs with IP addresses (Privacy, in `docs/backlog.md`), and included in the person's data export.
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

- [ ] **Review the audit-table lock** (`forbid_changes`, `src/models/append_only.rs`): inspect the triggers on a real deployment (the error people and logs see, the behaviour with `migrate:fresh` and the restore), and check whether every deployment region needs it as is. Some regions' privacy law requires erasing or correcting personal data that the lock now refuses; decide per region whether anonymization through the trigger (Data governance in `docs/backlog.md`) is enough, or the lock must allow more.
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
- [ ] **Export an organization's data:** copy its files from the single `tenants/<id>/` prefix (see Tenant-first object keys) into a ZIP with readable filenames, alongside metadata as CSV or JSON: original filenames, folders, workflows, signatories and times, and the audit trail, keeping the UUIDs there. Quarantined files are left out (malware) and listed in the metadata instead. Shares its format with the audit export (Explicit audit and export behaviour, under Before a pilot), and is what an organization gets when it leaves (Support, security updates and data retention).
- [ ] **Time zones, what's left.** Times show in each person's timezone across the app (see Organization administration in `docs/features.md`). Still to do: hovering a time on evidence pages (audit history, approvals, download logs) shows it in UTC too; platform admins set an organization's timezone (they start on UTC); and any email or Telegram message that gives a time writes it in the recipient's timezone, naming the zone (none do yet).
- [ ] **Organization alerts, what's left.** They're worked out on each load and shown on `/organization` to those who can fix them (see Organization administration in `docs/features.md`); the first is workflows waiting on someone who can't sign. Still to do:
    - [ ] Show them in the app's announcement banner too (see Deployment and operations), so admins see them without opening `/organization`.
    - [ ] Members whose email breaks the required email domains (see Sign-in), for `users.manage`.
    - [ ] Decide whether the alerts also reach those admins as a notification (in-app, email, Telegram) when one first appears, through `notifications::notify` and its usual settings.
- [ ] Bulk user upload from a CSV.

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

## Frontend

- [ ] **Audit the frontend for accessibility and friendliness, then clean it up.** Go through every page (`resources/js/pages/`, with the components in `resources/js/components/`; about 94 files, built on Mantine) in a real browser with Claude's frontend tools (Claude in Chrome: screenshots, the accessibility tree, console errors), keyboard only and with a screen reader, in light and dark mode and on a phone-sized window. Record findings here as items, then fix them:
    - Keyboard: every control reachable and usable in a sensible order, visible focus, dialogs and menus that trap and return focus, no action that needs a mouse (signature placement in `PdfSignaturePlacement.tsx` and the `SignaturePad` need a keyboard way).
    - Screen readers: labels on every input and icon-only button, headings in order on each page, status and errors announced (flash messages, form errors, live updates in the bell), tables with headers.
    - Contrast and colour: WCAG AA for text and controls in both colour schemes, and nothing told by colour alone (badges, statuses, the approval timeline).
    - Friendliness: plain wording and consistent names for the same thing across pages, empty states that say what to do next, confirmation before anything that can't be undone, loading and error states on every query, and error messages that say how to fix the problem.
    - Drawers over modals: forms and details that open over a page (adding members, access, workflow changes, settings) move from `Modal` to Mantine's `Drawer`, so the page stays in view beside them and long forms scroll naturally; 23 files use modals today, 3 use drawers. Short yes-or-no confirmations (`modals.openConfirmModal`, 21 places) stay as modals unless they hold a form.
    - Clean-up: components duplicated across pages merged, dead code and unused props removed, and the same patterns (page header, tables, forms, action menus) used everywhere.
    - The whole approval flow first (upload, building the workflow, placing boxes, reviewing, signing, the signed copy), since every member goes through it.
    - Toasts on phones: they show at the bottom left (`app.tsx`), clear of dialogs and right-hand drawers on a desktop, but a full-screen drawer (the workflow builder in `Documents/Index.tsx` on a phone) still has them over its bottom edge, and error toasts stay until dismissed. Check it and, if they cover the drawer's buttons, show them at the top while a full-screen drawer is open.
    - Phone-sized screens for reviewing and signing (see "Mobile-friendly review and signing" under After the pilot).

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
        - [ ] `MAINTENANCE_MODE=on` (with an optional `MAINTENANCE_MESSAGE`) in the app's environment, read at boot and checked before the flag. Deploys use it to serve the maintenance page while migrations run (see Deploys behind a maintenance container).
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
- [ ] **A routine for framework upgrades.** Laravel for Rust is at 0.1.x, so a minor version can change behaviour. Write down how to upgrade it (and `laravel-openapi`) in the README: read its changelog, upgrade alone in one commit, run the tests on SQLite and Postgres, the races and `npm run types:api`, and rehearse a deploy. And what to do when a version has a bug we need fixed first: pin, patch through `[patch.crates-io]` with the fix sent upstream, and an item here to drop the patch. Pin the exact version in `Cargo.toml` and watch its releases and advisories, so we're never surprised by a fix we need, and know whether we'd patch or fork it.
- [ ] **Framework defaults everywhere, with every override documented.** The framework picks each implementation from the environment (`FILESYSTEM_DISK`, `QUEUE_CONNECTION`, `MAIL_MAILER`, `CACHE_STORE`, `SESSION_DRIVER`, `BROADCAST_CONNECTION`, `DB_CONNECTION`), so code should use the default (`storage::…`, `mail`, `queue`, `cache`) and never name a disk, connection or driver, unless it truly needs a specific one. Go through the whole app, change anything that names one without needing to, and list the deliberate overrides with their reason in a new `docs/framework-overrides.md` (linked from the README), each with a test that fails if it's wrong. A first search found no named disks, queues or stores; what bypasses or extends the framework:
    - The S3 SDK used directly: presigned downloads and uploads (`src/downloads.rs`) and the bucket setup (`src/console/setup.rs`). These only work on an S3 disk, so say what happens on `local` (development, tests).
    - Custom HTTP clients: Telegram (`src/telegram.rs`, `src/console/telegram_setup.rs`), live updates (`src/live_updates.rs`) and the Mailpit mailer (`src/notifications/mailpit.rs`, added as a custom mailer in `src/app.rs`).
    - The `postgres` connection added with a fallback URL in `src/config/database.rs`, and the test environment's settings (`src/testing.rs`).
    - Also check: listeners, jobs and events that pick a queue or connection, channels, rate limiters, and anything reading an env variable directly instead of through config.
- [ ] **Tighten `app_user`** (`infra/production/README.md`, "The database users"). The app now logs in as `app_user`, which owns nothing, and migrations and restores run as `migration_user`; what's left. First, now (Next up):
    - Limits on `app_user`, set by the users script: `statement_timeout`, `lock_timeout`, `idle_in_transaction_session_timeout` and a `CONNECTION LIMIT`, so one slow query or stuck transaction can't hold every request or every connection. `migration_user` gets none, so long migrations still finish.
    - A check that fails when a table's privileges differ from what's intended, run after migrating in `deploy.sh` and in a test on Postgres. It catches a table created as the superuser, which `app_user` can't use.
    - Only `SELECT` and `INSERT` on the audit tables (their triggers already refuse changes), and nothing on `migrations`.

    After "Soft deletes only in the app's tables", below:
    - `DELETE` only where the app needs it: the framework's tables (`jobs`, `job_batches`, `cache`, `cache_locks`, `sessions` and the like) and whatever still hard-deletes. Default privileges grant the same to every new table, so this needs a grants step after each migration rather than the users script alone.
- [ ] **Deploys behind a maintenance container,** so people see a maintenance page for the minute a deploy takes, never errors from old code on a changing schema, and traffic moves only to containers that are healthy. Built with Traefik, which already routes every request (`infra/production/docker-compose.yml`), and the migration step in `deploy.sh`. `deploy.sh` does, in order:
    1. Pull or build the next image; nothing changes yet, so a failed build leaves the current version serving.
    2. Start a maintenance container: the current image with `MAINTENANCE_MODE=on` (Scheduled maintenance's database-free switch). No rebuild, since the switch is read at boot, so it's the exact code already running. Once it's healthy, Traefik sends every request to it; it answers `503` with the maintenance page and `Retry-After`, and `/up` for its own health check.
    3. Stop the current `queue` and `scheduler` (letting running jobs finish, up to a timeout), so no old code writes during the migration. `reverb` stays up; live pages reconnect afterwards.
    4. Run migrations and the permissions seeder as `migration_user`, then the grants check.
    5. Start the next version's `app`, `queue` and `scheduler`, and wait until the app is healthy.
    6. Switch Traefik from the maintenance container to the next version.
    7. Clean up: remove the maintenance and previous containers, record the tag in `.env`, prune old images.
    - The switch: one router whose service is chosen through Traefik's file provider (a dynamic config file `deploy.sh` rewrites, which Traefik reloads atomically), rather than container labels, which can briefly send traffic to both or to neither while containers start and stop.
    - If anything fails before step 6, traffic stays on the maintenance container and the ops group is alerted. Each migration runs in its own transaction, so a failing one rolls back but those before it in the same deploy stay committed. If none committed, `deploy.sh` returns traffic to the current version; otherwise going back needs a restore, so it stays on the maintenance page and says so.
    - Uploads while it's on: the RustFS webhook reaches `http://app:8000` inside the network, so route it to the maintenance container too and let it fail; `CheckStaleUploads` finishes those uploads afterwards (see Uploads during a database outage). Queued jobs written by the previous version must still run on the next one, so job payloads change only in backward-compatible ways.
    - This is a short planned outage by design, not zero downtime: two versions can't share a schema, because each version's models expect exactly the columns its own migrations made and crash on any other, so no version ever runs against a schema it wasn't built for.
- [ ] **Soft deletes only in the app's tables,** so the app role needs no `DELETE` and every removal can be traced. Today about 30 hard deletes remain (search `src` for `.delete()`, leaving out `dev_workflow_races`):
    - Memberships and what leaving takes with it (`TenantUser::remove`: `tenant_users`, `group_members`, `group_share_grants`, `folder_shares`), group edits (`Group` members and share grants), unsharing a folder (`folder.rs`).
    - `recall_approval_members`.
    - Settings and rules cleared back to the default (`dynamic_platform_config`, `dynamic_tenant_config`, `platform_config_rules`, `tenant_config_rules`, the three notification-setting tables) don't soft-delete: the row stays and its value becomes "inherit" (null), so there's no `deleted_at`, no pile of rows from switching a setting back and forth. Nothing records setting changes today (flags have `feature_changes`); if their history matters, add a change log like it rather than keeping deleted rows.
    - Disconnecting Telegram (`telegram_accounts`, two places), a draft's fields and signatories (`workflows/update_action.rs`, `fields_update_action.rs`, `workflow_signatories/mod.rs`).
    - Deleting an organization (`platform/tenants/destroy_action.rs`, 13 tables): soft-delete the organization and its rows, or decide it stays a hard delete run as the owner role by a console command.
    - Signing someone out after two-factor changes (`two_factor.rs`, `sessions`) is a framework table and stays.
    - Per table: a `deleted_at` column (in its create migration while not live), unique indexes made partial (`WHERE deleted_at IS NULL`) so a row can be added again, every query filtering deleted rows out (as soft-deleted models do now, with `deleted_at.is_null()` and a `soft_delete` method like `Folder`'s and `Group`'s), and `ON DELETE CASCADE` foreign keys reviewed, since nothing cascades any more.
    - Access tables first, with tests: once `tenant_users`, `group_members`, `group_share_grants` and `folder_shares` are soft-deleted, every access check must leave deleted rows out, or a removed person keeps access. Tests that a person removed from an organization, a group or a folder share loses access through every route that rows grant (folders, documents, workflows, sharing, the documents channel), and a search for queries on those tables without `deleted_at.is_null()`.
    - Personal data: soft-deleted rows still hold it, so the person's data export and the account anonymization (Organizations and platform) cover them, and retention rules say how long they're kept.
    - A test on Postgres that runs through the app as the app role, so a missed hard delete fails.
- [ ] Clean up orphaned files: `storage:audit` only reports files with no document (a signed copy whose save failed, a crash between upload and commit). Add a `--clean` that deletes those older than a day, and run it from the daily task.
- [ ] **Split `infra/` into `infra/dev/` and `infra/production/`,** with `infra/README.md` kept for what both share. Today the local setup sits at the top of `infra/`, beside `production/`.
    - [ ] Grep the repository for `infra/` first, to list every path to change, and again afterwards to catch stale ones.
    - [ ] Create `infra/dev/` and move the local files into it: `docker-compose.yml`, `.env.example`, `setup-local-database-users.sh`, `certs/`, and `traefik/dynamic.yml`, which only the local Traefik reads (production routes by container labels; the planned deploy switch would get its own file under `production/`). Each person moves their own `infra/.env` (gitignored) into `infra/dev/`; the Compose project is named (`name: paperless`), so the volumes and their data stay.
    - [ ] Keep `postgres/create-users.sh` at the top, shared: the dev Compose file mounts it as `../postgres/create-users.sh` after the move, and production's `database/docker-compose.yml` already does.
    - [ ] Update the paths: the dev Compose file's `build.context` (`..` becomes `../..`) and its volume mounts, `src/console/dev_certs.rs` (`infra/certs`), `.gitignore` (`/infra/certs`), comments in the scripts and `.github/workflows/publish.yml`, `docs/features.md`, and items here. Released `CHANGELOG.md` entries stay as they are.
    - [ ] Rewrite `infra/README.md` for what's shared (the two database users and their privileges, the Postgres version, how the folders fit together), and keep each folder's README to its own job: `dev/README.md` the local setup step by step (from today's `infra/README.md`), `production/README.md` the server.
    - [ ] Update the main README's setup commands (`docker compose -f infra/docker-compose.yml …`) and "Deploying to a server" wherever they cite the old paths.
- [ ] Replace the Laravel logo in the README's header with Paperless's own.
