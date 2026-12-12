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
    - [ ] Brute-force protection beyond rate limits: back off per account after repeated failures, and alert the person on a sign-in from somewhere new.
    - [ ] SSRF: the app only calls Telegram's API and Mailpit, never a URL a person typed. Keep it that way, and when webhooks for integrations arrive (Someday), refuse private and link-local addresses and follow no redirects.
    - [ ] Dependency and container scanning in CI: `cargo audit` and `cargo deny` (advisories, licences, sources), `npm audit`, and an image scan (Trivy or Grype) of the published image, failing the build on high-severity findings with a documented way to accept one.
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
    - [ ] **Lifecycle rules:** abort incomplete multipart uploads after a day, expire objects under `quarantine/` (malware scanning) after their retention, and never expire anything under `documents/`. Deleting a document's file stays the app's job, not a rule's.
    - [ ] **CORS:** the presigned `PUT` (and the preview's `GET`) only from the platform domain and organization domains (`https://*.<platform domain>`, plus organizations' own domains, updated when an organization's domain changes), with only the methods and headers those requests use. Today RustFS's default may allow any origin.
    - [ ] **Orphans:** `storage:audit` reports files with no document; cleaning them is under Deployment and operations.
    - [ ] Metadata binding on presigned uploads: the HMAC decision under Documents and uploads.
    - [ ] **`storage:check`,** run daily by the scheduler and by hand, compares the bucket with what `setup` sets (policy, public access, encryption, lifecycle, CORS, the upload notification and its `documents/` filter) and alerts ops on any difference, naming it. It also tests what matters directly: an anonymous `GET` of a known object must be refused, a presigned `PUT` from an origin not on the list must be refused by CORS, and a write by the app's credentials to another bucket must fail. `setup --fix` puts a drifted setting back.
- [ ] **Backups.** Nightly encrypted restic backups and `restore.sh` are built (see Operations in `docs/features.md`); the off-site repository and the rehearsal are in `TODO.md`. Still to do: a rehearsal on a schedule (quarterly, say), WAL archiving if a day's recovery point is too long, and a disaster-recovery runbook beyond the restore itself (who decides, who's told, DNS). The support and security-update policy that goes with it is under Shared-instance operations in `TODO.md`.
- [ ] **Data governance.** Export and deletion of a person's data (Organizations and platform); retention and legal holds (Someday); also an organization's full export (documents, signed copies, audit history, members) when it leaves, and its deletion afterwards with a certificate of deletion. Document where data lives and what leaves the deployment (email provider, Telegram), and decide a policy for deployments in more than one region. Anonymizing a person must rewrite the names and emails kept in the audit tables, which `forbid_changes` refuses today: give it one deliberate path through the trigger (such as a function run by a role only it uses), and record each anonymization.
- [ ] **Privacy.**
    - [ ] Retention for IP addresses and logs (impersonation logs, sign-in history, audit IPs, application logs), shorter than for documents.
    - [ ] Uploaded PDFs keep their own metadata (author, software, sometimes hidden edits); decide whether to show it, warn about it, or strip it from the signed copy.
    - [ ] Notification content: emails and Telegram messages name a document and its organization; an organization setting to send them without the document's name ("You have a signature waiting").
    - [ ] Impersonation is visible to the person afterwards (Identity assurance).
    - [ ] A privacy notice for deployments to adapt, and a statement that Paperless sends no telemetry (check the frontend and dependencies for any).
- [ ] **Availability.** Alerts already cover a stuck queue and failed jobs; add the scheduler not running (its heartbeat missing), queue saturation (wait time, not only count), Postgres connections and long-held locks, RustFS unreachable, and rate limits tuned from real traffic. Stale-job recovery is in Dead-letter handling (Deployment and operations).
- [ ] **Operations.** Metrics (request latency and errors, queue depth and wait, job durations, upload and signing counts) exported for Prometheus, health checks for each dependency, log rotation and retention, an incident-response runbook (who's told, how users are informed, the post-incident review), user-facing status and error messages, and written upgrade and rollback procedures (rolling back needs migrations to be backward-compatible for one release once live).
- [ ] **Legal and commercial.** Terms of service and a data-processing agreement, liability limits, support levels and response times, acceptance criteria for a customer's pilot, terms for customers reviewing the source, the licence and trademark, and a review of electronic-signature law in each pilot's jurisdiction (eIDAS, ESIGN/UETA, local law), noting which documents can't be signed electronically there.
- [ ] **Security transparency.** A vulnerability disclosure policy and `/.well-known/security.txt`, supported versions and how long each gets security fixes, an SBOM with each release (`cargo cyclonedx` and the image's), release provenance (signed images and build attestations from `publish.yml`), the independent review's summary once published, and remediation timelines by severity.
- [ ] **Customer onboarding.** A demo environment reset nightly (building on `setup:fresh:dev`'s demo data), provisioning a new organization end to end (domain, admin, roles, settings, logo) from one command or page, starting roles that fit common setups, an account-recovery process an organization can follow, operator documentation, and defaults that are safe without configuration (two-factor required for admins, the scanner on, discovery emails off until chosen).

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
- [ ] Organization stamps: an image of the organization's seal, uploaded on the Organization page (checked in the sandbox like logos), placed as its own box type beside signature, date and text boxes. Decide who may apply it (a permission such as `organization.stamp`, held by the signatory placed on it) and record in the audit trail who stamped and the stamp image's hash, as for signatures (`document_workflow_fields.type`, `signing::stamp`).

### Documents

- [ ] Seal signed copies with a certificate-based digital signature (PAdES), the organization's or the platform's, so any PDF reader shows tampering: now "Cryptographic PDF signatures through a replaceable signing provider" in `TODO.md` (Workflows), where one Paperless key is one of the options, along with key custody. A trusted issuer's certificate, the step towards advanced electronic signatures (see the README's "Signature type"), plugs into its provider later.
- [ ] Document versioning and supersession: a new version of an approved document, linked to the one it replaces.
- [ ] Retention and legal-hold policies: how long documents and their history are kept, and holds that stop deletion.
- [ ] Search across documents, workflows and audit history.

### Reporting and integration

- [ ] CSV exports and reports.
- [ ] Saved filters and dashboard views.
- [ ] Webhooks and an API for integrations.

### Organizations and accounts

- [ ] Single sign-on (SAML, OIDC) and SCIM provisioning for larger organizations.
- [ ] Organization branding beyond the logo, and its own landing page.
- [ ] More per-organization settings: sign-in, notifications, PDF size limits and storage, building on `tenant_configs` and the Sign-in features.

### Quality and operations

- [ ] Mobile-friendly review and signing.
- [ ] Accessibility review, including keyboard-only and screen-reader use of the whole approval flow.
- [ ] An operational health page for platform admins.
