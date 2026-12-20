# Paperless — Backlog

Work that isn't near-term: the security and compliance backlog, kept as a reference for the threat model and security review, and ideas for someday. Near-term work is in [`TODO.md`](../TODO.md); move an item there when it's next. Items here refer to sections of `TODO.md` by name ("Documents and uploads", "Next up").

## Security and compliance

One item per area, for what isn't covered elsewhere. Each links to its own section where the roadmap already has the work.

- [ ] **Email security.** Sending domains set up with SPF, DKIM and DMARC (start at `p=none` with reports, then `quarantine`), documented per deployment and checked by `laravel ops:check-email` (DNS lookups for the configured `MAIL_FROM` domain). Every link in an email (password reset, set-your-password, registration, sign-in pages) expires, is single-use where it signs someone in, and is built only from stored domains, never the request's `Host`. Account emails are rate limited per address and per IP, as `/find-organization` already is. Required email domains per organization are under Sign-in.
- [ ] **Identity assurance and the session lifecycle.** Two-factor, required for privileged roles, with recovery, and confirming identity when signing are done, plus:
    - [ ] **Sessions you can see and end.** Settings lists a person's sessions (device, browser, IP, sign-in time, last active), each one revocable, with "Sign out everywhere else". Admins can end all of a member's sessions; disabling an account already does. Sessions already live in the `sessions` table; record the user, IP and user agent there, or in a `user_sessions` table keyed by session id.
    - [ ] **Ended for you when it matters:** changing the password (the framework already signs other devices out), setting up, removing or resetting two-factor, losing a privileged role, being removed from an organization (that organization's sessions), and an email change.
    - [ ] **Timeouts:** an idle timeout and an absolute lifetime, both settings (`PlatformConfigKey` for the platform, a `ConfigKey` an organization may shorten, never lengthen). Remember-me lasts 400 days by default; shorten it (30 days, say), and don't offer it to platform admins. A remembered sign-in still asks for two-factor once the device's own trust expires.
    - [ ] **Sign-in history:** successful and failed sign-ins, two-factor challenges, recovery-code use, password resets and session revocations, with IP and browser, kept in the user log (Organizations and platform) and shown to the person under Settings. Email them on a sign-in from a new device, and when a recovery code is used.
    - [ ] **Reset and set-your-password links expire.** Reset links last 60 minutes and work once (the framework's default); state it in the email, and show an "expired link" page (`Passwords::validate`) rather than failing on submit. Set-your-password links for new members may need longer (a day or two), through their own token. Admins can see a reset link they send (`PASSWORD_RESET_LINK`, to hand it over directly); never for a privileged account, whose link only goes by email. Registration codes already expire after 10 minutes.
    - [ ] Switching organizations re-checks membership and two-factor requirements on the organization's own domain.
    - [ ] **Decide: passwords in their own table** (`user_passwords`: `user_id`, `password_hash`, `set_at`, `set_by_user_id`, `reason` (chosen, reset, set by an admin, first password), `expires_at`, `replaced_at`), so a person's passwords have a history and an expiry, and can be checked against reuse.
        - The constraint: the framework's `#[derive(Authenticatable)]` expects `password: PasswordHash` on `User` and a `password` column on `users`, and its sign-in (`attempt`), password reset and "log out other devices" read and write that column.
        - Option A, history beside it: `users.password` stays the live hash the framework uses, and `user_passwords` records each change (hash, who, why, when) in the same transaction as every password write, from one function, so they can't drift. Expiry and reuse checks read the history. Least work, keeps the framework's flows; the cost is the hash in two places.
        - Option B, the table is the source: `users.password` goes, sign-in and reset become our own (`hash::check` against the live row), and the framework's password features are replaced. Cleaner data; more code to own and test, and a check that the session guard and `Passwords` can work without the column.
        - Either way: expiry is a setting (off by default, as current guidance against forced rotation recommends; on for organizations that require it), checked at sign-in, with the person asked to choose a new one and warned a few days ahead. Reuse of the last N is refused. The app isn't live, so the `users` create migration changes in place.
    - [ ] Impersonation controls: reason required, time-limited, never while signing, shown to the impersonated person afterwards (in their notifications and sign-in history), and an organization setting to forbid it outside support requests.
- [ ] **Application security.** CSRF is on everywhere (the framework's `PreventRequestForgery`), and sign-in, registration and presigned URLs are throttled; add:
    - [ ] Review CORS: only the app's own origins, and RustFS's bucket CORS limited to the platform domain and organization domains, for the presigned `PUT`.
    - [ ] Brute-force protection beyond rate limits: let a browser the person has signed in from before past the 20 tries an hour per email, so someone guessing can't keep them out, and alert the person on a sign-in from somewhere new.
    - [ ] SSRF: the app only calls Telegram's API and Mailpit, never a URL a person typed. Keep it that way, and when webhooks for integrations arrive (Someday), refuse private and link-local addresses and follow no redirects.
- [ ] **Tenant isolation enforced by the database (Postgres row-level security),** a third lock under `Model::scoped`, the clippy rule on unscoped reads and `ensure_belongs_to` (Tenancy and deployment in `docs/features.md`), so a forgotten filter returns nothing instead of another organization's rows. Moved here from the roadmap: the app's own checks were judged enough for now.
    - [ ] A policy per tenant-owned table (`ENABLE` and `FORCE ROW LEVEL SECURITY`, `USING` and `WITH CHECK` on `tenant_id = current_setting('app.tenant_id', true)::uuid`), failing closed with no organization set. Decide the tables without one: the framework's (`jobs`, `cache`, `sessions`), `users`, `tenant_users`, and audit tables whose `tenant_id` is null for platform entries.
    - [ ] The blocker: setting the organization for each query. The framework's pool has no checkout hook the app can use (`before_acquire` in `laravel-rust-database`'s `pools.rs` is fixed, `init_sql` runs once per connection) and transactions are passed explicitly, so `SET LOCAL` has nowhere to live. The preferred fix is a checkout hook (patched or upstream) that sets `app.tenant_id` from the request's hidden `tenant_id` context and resets it on release; a transaction per request would mean threading `tx` through every query.
    - [ ] A `platform` connection as a role with `BYPASSRLS` (granted by `db:grants`) for the cross-organization paths the `unscoped()` calls mark; those that only start from an id (jobs, listeners, the storage webhook, the creating hooks) set the organization once they know it instead.
    - [ ] Tests on Postgres: nothing visible with no organization set, a missing filter still returns only the current organization's rows, a write into another organization is refused.
- [ ] **Workflow integrity.** Most is in Workflows and Data integrity; also write the state invariants down in `docs/workflow-design.md` as rules (for example "an approved workflow has every level completed and a signed copy, or a failed attempt being retried"), each enforced by a constraint or a guard and named by a test. Plus replay and idempotency tests for every action (a repeated request or job changes nothing), and the notification outbox (Reliable communication).
- [ ] **Audit evidence.**
    - [ ] An immutable audit export with a signed summary (moved here from Someday): a workflow's history, its documents' hashes and the signed copy's, in a documented format (JSON plus a readable PDF), with a summary signed by the platform's key so it can be checked offline.
    - [ ] Clock authority: servers sync with NTP, every timestamp is stored in UTC from the database's clock (not the browser's), and the deployment docs say so. Decide whether signed copies need an RFC 3161 timestamp from a trusted authority (through the signing provider, Workflows in `TODO.md`).
    - [ ] Retention and legal review: how long audit entries are kept (Retention under Someday) and a legal review of the audit trail as evidence, per jurisdiction where pilots run.
    - [ ] Separate explanations of electronic and digital signatures (see Before a pilot).
- [ ] **Secrets and cryptography.**
    - [ ] Rotation for every secret, written down: `APP_KEY` (sessions and signed URLs), the RustFS webhook token (Documents and uploads), storage keys, mail and Telegram credentials, with which ones sign people out.
    - [ ] Secrets from files as well as variables (`*_FILE`, for Docker secrets) so a secrets manager can provide them; never logged or shown in page data.
    - [ ] Reproducible builds: pinned toolchains and base images (by digest), `Cargo.lock` and `package-lock.json` respected, and the same commit producing the same image.
- [ ] **Object storage, set up and checked.** `setup` (`src/console/setup.rs`) only creates the bucket and its upload notification; nothing sets or checks the rest. Each of these is applied by `setup` through the S3 API, and checked by `storage:check` (below):
    - [ ] **Private bucket:** no anonymous access (no public policy or ACLs, and block public access where RustFS supports it), and a bucket policy that allows only the app's credentials, limited to what it does (`GetObject`, `PutObject`, `DeleteObject`, `ListBucket` on this bucket). Separate credentials per deployment, never RustFS's root user; the spool bucket (Documents and uploads) gets its own.
    - [ ] **Encryption:** in transit it's already HTTPS (the app and browsers reach RustFS at `https://s3.<domain>` through Traefik); keep it that way, and refuse an `http://` endpoint outside local development. At rest: RustFS's server-side encryption with a key that isn't stored beside the data, or an encrypted disk. Find out what RustFS 1.0.7 supports, and document the choice.
    - [ ] **Lifecycle rules:** abort incomplete multipart uploads after a day, expire quarantined files (malware scanning) after their retention, and never expire anything in an organization's `documents/`. Quarantine is per organization (`tenants/<id>/quarantine/`) and a rule filters on one prefix, so tag a file when it's quarantined and expire by the tag. Deleting a document's file stays the app's job, not a rule's.
    - [ ] **CORS:** the presigned `PUT` (and the preview's `GET`) only from the platform domain and organization domains (`https://*.<platform domain>`, plus organizations' own domains, updated when an organization's domain changes), with only the methods and headers those requests use. Today RustFS's default may allow any origin.
    - [ ] **Orphans:** `storage:audit` reports files with no document; cleaning them is under Deployment and operations.
    - [ ] Metadata binding on presigned uploads: the HMAC decision under Documents and uploads.
    - [ ] **`storage:check`,** run daily by the scheduler and by hand, compares the bucket with what `setup` sets (policy, public access, encryption, lifecycle, CORS, the upload notification, which the app filters to `tenants/<id>/documents/`) and alerts ops on any difference, naming it. It also tests what matters directly: an anonymous `GET` of a known object must be refused, a presigned `PUT` from an origin not on the list must be refused by CORS, and a write by the app's credentials to another bucket must fail. `setup --fix` puts a drifted setting back.
- [ ] **Backups.** Nightly encrypted restic backups and `restore.sh` are built (see Operations in `docs/features.md`); the off-site repository and the rehearsal are in `TODO.md`. Still to do: a rehearsal on a schedule (quarterly, say), WAL archiving if a day's recovery point is too long, and a disaster-recovery runbook beyond the restore itself (who decides, who's told, DNS). The support and security-update policy that goes with it is under Shared-instance operations in `TODO.md`.
- [ ] **Data governance.** Export and deletion of a person's data (Organizations and platform); retention and legal holds (Someday); also an organization's full export (documents, signed copies, audit history, members) when it leaves, and its deletion afterwards with a certificate of deletion. Document where data lives and what leaves the deployment (email provider, Telegram), and decide a policy for deployments in more than one region. Anonymizing a person must rewrite the names and emails kept in the audit tables, which `app_user` can't change (`db:grants`): give it one deliberate path, such as a command run as `migration_user`, and record each anonymization.
- [ ] **Privacy.**
    - [ ] Retention for IP addresses and logs (impersonation logs, sign-in history, audit IPs, application logs), shorter than for documents.
    - [ ] Uploaded PDFs keep their own metadata (author, software, sometimes hidden edits); decide whether to show it, warn about it, or strip it from the signed copy.
    - [ ] Notification content: emails and Telegram messages name a document and its organization; an organization setting to send them without the document's name ("You have a signature waiting").
    - [ ] Impersonation is visible to the person afterwards (Identity assurance).
    - [ ] A statement that Paperless sends no telemetry (check the frontend and dependencies for any), for the privacy policy (in `TODO.md`).
- [ ] **Availability.** Alerts already cover a stuck queue and failed jobs; add the scheduler not running (its heartbeat missing), queue saturation (wait time, not only count), Postgres connections and long-held locks, RustFS unreachable, and rate limits tuned from real traffic. Stale-job recovery is in Dead-letter handling (Deployment and operations).
- [ ] **Operations.** Metrics (request latency and errors, queue depth and wait, job durations, upload and signing counts) exported for Prometheus, health checks for each dependency, log rotation and retention, an incident-response runbook (who's told, how users are informed, the post-incident review), user-facing status and error messages, and written upgrade and rollback procedures (rolling back needs migrations to be backward-compatible for one release once live).
- [ ] **Legal and commercial.** (The terms of service, privacy policy and data-processing agreement a pilot needs are in `TODO.md`, under Must have to start.) Support levels and response times, acceptance criteria for a customer's pilot, terms for customers reviewing the source, the licence and trademark, and a review of electronic-signature law in each pilot's jurisdiction (eIDAS, ESIGN/UETA, local law), noting which documents can't be signed electronically there.
- [ ] **Security transparency.** A vulnerability disclosure policy and `/.well-known/security.txt`, supported versions and how long each gets security fixes, an SBOM with each release (`cargo cyclonedx` and the image's), release provenance (signed images and build attestations from `publish.yml`), the independent review's summary once published, and remediation timelines by severity.
- [ ] **Customer onboarding.** A demo environment reset nightly (building on `setup:fresh:dev`'s demo data), provisioning a new organization end to end (domain, admin, roles, settings, logo) from one command or page, starting roles that fit common setups, an account-recovery process an organization can follow, operator documentation, and defaults that are safe without configuration (two-factor required for admins, the scanner on, discovery emails off until chosen).

## Someday

Ideas for making Paperless fit real internal approval processes. Probably most valuable first: dynamic approvers, single sign-on, and document versioning. Templates and the rest of reminders and deadlines have moved to `TODO.md`.

### Approvers and routing

- [ ] **Dynamic approvers.** Each level's approvers are a typed rule, never a script or expression language: `All(..)` / `Any(..)` groups of `User`, `Role`, `Group`, `DocumentOwner` and `TenantPermission`, later department, manager and custom attributes.
    - [ ] Rules resolve to people when the workflow is created and the result is stored, so later changes to roles, groups or members don't alter a running workflow. Record which rule produced each participant.
    - [ ] Resolution deduplicates, refuses disabled accounts and non-members, and refuses an empty level; decide whether one person may appear in several levels.
    - [ ] Keep resolving approvers separate from guards that decide whether a workflow may start, advance or be recalled.
- [ ] Conditional levels: a level that applies only when a condition holds (amount, department, document type).
- [ ] Department or group-based routing, building on the dynamic approvers and on folders that show workflows (Folders and groups in `docs/features.md`).
- [ ] Document templates: reusable documents to start from.

### Running approvals

- [ ] **Mobile-friendly review and signing,** on phone-sized screens: the document viewer, placing and drawing a signature, and the decision buttons.
- [ ] **Escalation,** on top of reminders and deadlines (see Workflows in `docs/features.md`): once a level is overdue, notify beyond its signatories, through the notification outbox like the reminders.
- [ ] **Reminding again once overdue:** whether overdue reminders repeat, how often and when they stop. Not needed for now (decided 2026-12-20): one half-way reminder, and the deadline passing recorded in the history. Nothing is ever decided for anyone; reassigning stays manual (`workflow_signatories`).
- [ ] **Time to sign in working days:** in the organization's timezone, with a weekend per organization (Friday and Saturday in the Maldives), public holidays later. Not needed for now (decided 2026-12-20): the time to sign is whole days from activation, weekends included. Test the maths across weekends and timezones.
- [ ] **Times to sign in workflow templates** ("Purchase approval: 1 day per level"), once templates exist (After the pilot in `TODO.md`).
    - [ ] Decide who: the workflow's creator only, the organization's admins, or a role the organization chooses; and whether it repeats.
    - [ ] It only notifies: it never approves or rejects for anyone. Reassigning stays manual (adding a signatory in someone's place and removing them).
    - [ ] Recorded in the workflow's audit log and the signed copy's audit trail, sent once however often the scheduler reruns.
- [ ] **Delegation and out-of-office** (back from `TODO.md`): a member hands their pending signatures to another member for a period, with the audit log showing who signed for whom. Until then, an admin can add someone in their place and remove them (`workflow_signatories`).
- [ ] Attachments on workflows, alongside comments (see Workflows).
- [ ] Bulk actions on documents and workflows.
- [ ] External or guest signatories, with careful identity checks and access limited to their one document.
- [ ] More field types, advanced recall rules (design §14).
- [ ] Organization stamps: an image of the organization's seal, uploaded on the Organization page (checked in the sandbox like logos), placed as its own box type beside signature, date and text boxes. Decide who may apply it (a permission such as `organization.stamp`, held by the signatory placed on it) and record in the audit trail who stamped and the stamp image's hash, as for signatures (`document_workflow_fields.type`, `signing::stamp`).

### Documents

- [ ] **Cryptographic PDF signatures through a replaceable signing provider** (PAdES, so any PDF reader shows tampering; moved back from `TODO.md`). A trusted issuer's certificate, the step towards advanced electronic signatures (see the README's "Signature type"), plugs into its provider later. Keep today's approval flow, identity confirmation, visible stamps and audit pages unchanged; once the finished copy is rendered, Paperless applies a standards-compatible PDF signature (PAdES/CMS) with a key it holds. Self-signed certificates to start, behind a provider boundary so a certificate from a trusted issuer (or a signing service) plugs in later without changing workflows or the audit trail. No change to what Paperless claims a signature is.
    - [ ] Decide whose key signs: one custodial key per signatory (a distinct signature per person, applied in level order) or one Paperless key attesting the finished copy. The provider boundary supports either; per signatory also needs a choice of per person or per membership, and what happens to a key when someone leaves or is anonymized (past signatures still verify, the key stops signing).
    - [ ] Choose the implementation: the RustCrypto `cms` crates and a hand-written lopdf incremental update, or an external signer. It must support several signatures, each added as an incremental update that leaves earlier ones valid.
    - [ ] Keys are encrypted at rest behind the key provider, never sent to the browser, with backup, rotation and revocation written down.
    - [ ] Order in `signing::sign`: render with audit pages, then encrypt if "Encrypt the signed copy" is on, then sign; encrypting rewrites the file, so it can't come after. The recorded SHA-256 and the verify page are of the file after the last signature.
    - [ ] The signed-copy Retry reuses existing keys and certificates; it never provisions new ones.
    - [ ] The audit log records the signatures (`workflow.signed_document_created` metadata: certificate fingerprints, signing order, when Paperless signed, distinct from the approval times).
    - [ ] Readers show a self-signed signature as "validity unknown": say so in the electronic-signature limits (Before a pilot in `TODO.md`). RFC 3161 timestamps (Audit evidence, above) come through the same provider later.
    - [ ] Tests: every signature verifies independently; a changed PDF is detected; several signatories; encrypted and unencrypted copies; a retry and a signing failure leave the recorded approvals unchanged.
- [ ] Document versioning and supersession: a new version of an approved document, linked to the one it replaces.
- [ ] Retention and legal-hold policies: how long documents and their history are kept, and holds that stop deletion.

### Reporting and integration

- [ ] **WhatsApp as a notification channel,** alongside in-app, email and Telegram, through Meta's WhatsApp Business Platform (Cloud API). Built like Telegram: a platform switch (`whatsapp`), each organization opting in (`whatsapp_notifications`), members connecting their own number, and the usual per-notification settings and `notification_deliveries` records.
    - [ ] Unlike Telegram, a business can only start a conversation with a message template Meta has approved. Each `NotificationType` needs its template, with the organization, title and link as parameters, and a type without one can't use WhatsApp.
    - [ ] Connecting: the member enters their number (E.164), Paperless sends a one-time code by template, and they enter it under Settings → WhatsApp. That records their opt-in, which WhatsApp requires; store the number, when it was verified, and when they opted out.
    - [ ] Messages are queued (`SendWhatsAppNotification`) and recorded like every channel (see Reliable communication), with Meta's delivery and failure statuses taken from its webhook.
    - [ ] Messages cost money per template message, unlike the other channels: decide who pays, and whether `tenant_configs` limits them per organization.
    - [ ] Setup: a Meta business account, a verified sender number and templates per environment; add a `whatsapp:setup` command like `telegram:setup`, and ops alerts when sending fails.
- [ ] **SMS as a notification channel,** once there's a reason, through the framework's SMS support (its `log` sender works the same way for development). Same shape as WhatsApp: platform switch, organization opt-in, a number verified by one-time code, queued and recorded deliveries. Messages cost money here too, so the same question of who pays applies; one verified number could serve both channels.
- [ ] **Search audit history,** and search by people's names (the header's search finds documents, workflows and folders by ID, email and name; see Foundation in `docs/features.md`).
- [ ] CSV exports and reports.
- [ ] Saved filters and dashboard views.
- [ ] Webhooks and an API for integrations.

### Organizations and accounts

- [ ] **Passkeys (WebAuthn)** as a second kind of factor beside the authenticator app (see Two-factor sign-in under Users and accounts in `docs/features.md`): registering and naming keys under Settings → Security, signing in with one at the challenge, removing them, and what an admin's reset clears.
- [ ] Single sign-on (SAML, OIDC) and SCIM provisioning for larger organizations.
- [ ] Organization branding beyond the logo, and its own landing page.
- [ ] More per-organization settings: sign-in, notifications, PDF size limits and storage, building on `tenant_configs` and the Sign-in features.

### Quality and operations

- [ ] **Run several app instances behind the load balancer.** Sessions, the cache (rate limits, `Lockable` and `LockModel` locks, `on_one_runner`) and the queue already live in Postgres (`SESSION_DRIVER`, `CACHE_STORE`, `QUEUE_CONNECTION` are `database`), and production already runs `queue`, `scheduler` and `reverb` as their own containers, so no request state is kept in one process. Untested with more than one instance. In order:
    - [ ] Load test first (many sign-ins, page loads and decisions at once) to see whether the app or Postgres runs out first, and whether more instances help at all.
    - [ ] Run two `app` instances (Compose `deploy.replicas`, or several hosts) on Postgres, with Traefik balancing between them: sign in on one and act on the other, and run `dev:workflow-races` against both. Migrations run once per deploy in `deploy.sh`, not once per instance. Check nothing writes to the container's own disk.
    - [ ] Only if the load test shows Postgres struggling: move the cache, locks and rate limits to Redis (`CACHE_STORE=redis`; the `redis` feature is already on), then sessions (`SESSION_DRIVER=redis`) if their reads show up too. Keep the queue in Postgres, so jobs survive restarts and can be enqueued in the same transaction as the change that caused them. Adding Redis means revisiting Scheduled maintenance (`TODO.md`), which assumes there's none.
    - [ ] Reverb: one instance is fine; several need its Redis scaling so a broadcast reaches every connection, and would make moving the cache to Redis nearly free.
    - [ ] Optionally a local Compose profile that runs the queue worker and scheduler on their own, like production.
- [ ] An operational health page for platform admins.
