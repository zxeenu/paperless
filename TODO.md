# Paperless — Roadmap and Document Workflow Design

## 0. Progress

### Foundation

- [x] Route decorators with compile-time registration and OpenAPI generation (`crates/route-macros`).
- [x] Generated TypeScript API types (`npm run types:api`).
- [x] Domain-based tenant identification, membership enforcement, platform admin route group.
- [x] `#[tenant_owned]` + `EnsureTenantOwnership` route middleware.
- [x] `Lockable` + `LockModel` route middleware (distributed locks, `409` on contention, released even if the request is cancelled).
- [x] `#[versioned]` optimistic concurrency: generated `versioned_update()` (atomic compare-and-swap) and `updating()` hook.
- [x] `versioned_update()` is the only write path for versioned models: the generated `updating()` hook rejects `update!`, and a `BEFORE UPDATE` trigger on `documents` and `document_workflows` rejects any update (bulk or raw SQL) that doesn't increment `version` by one.
- [x] `EnsureVersion` route middleware: compares bound model version with request `version` (`422` if missing, `409` if stale), used by `PATCH /documents/{document}`.
- [x] Expose `version` in page props where records are edited (`DocumentListItem`).
- [x] Row-level locking (`lock_for_update`) for workflow decisions. Everything that changes a running or starting workflow locks its row first (decide, start, placing boxes, the signed copy), on top of the `LockModel` request lock; draft edits are guarded by the workflow's version. A `versioned_update()` that changes nothing is a `409`, never silently dropped.
- [x] Document upload via presigned URLs, RustFS webhook, `DocumentUploaded` broadcast.
- [x] Tenant-scoped document list with per-status workflow counts.
- [x] Light/dark theme.
- [x] Apply `#[tenant_owned]` to `DocumentWorkflow` and its child models.
- [x] Apply `#[versioned]` to `DocumentWorkflow`: every workflow write (edit draft, start, level activation, approve, reject) goes through `versioned_update()`, so each bumps `version`. Editing a draft returns `409` if the workflow changed since it was loaded.
- [ ] Route-level tenant scoping for workflow children through their parent workflow.
- [x] Workflows list (`/workflows`): status tabs with counts, search by workflow or document, type, progress, and draft actions. Shows only workflows the user started or is a signatory in; the documents list shows only the user's own uploads.
    - [x] Direct routes follow the same rules: approvals page for the workflow's creator and signatories; document download for its uploader and its workflows' creators and signatories; renaming and creating a workflow for the uploader; loading, editing, placing and starting a draft for its creator. The checks are `Document::is_uploaded_by` / `involves` and `DocumentWorkflow::is_started_by` / `involves`.
    - [ ] Replace those checks with `#[policy]` structs, adding department-head and permission-based access.
    - [x] Roles and permissions: `permissions` (mirrors the `PermissionName` enum, kept in step by the `permissions` seeder), tenant-scoped `roles`, `role_permissions`, `user_roles` (`RoleAssignment`) and `user_permissions`. Role assignments and direct grants can expire; roles, grants and assignments can be deactivated (tenant admins) or deleted (platform admins). `User::has_permission(tenant_id, name)` checks direct grants and roles.
    - [x] `DocumentPolicy::start_workflow`: the uploader, or anyone with `workflows.start` in the document's tenant, may create a workflow on a document (`POST /documents/{document}/workflows`).
    - [x] `DocumentPolicy::download`: people involved with the document (uploader, workflow creators, signatories), or anyone with `documents.download_any` in its tenant, may get a download link.
    - [x] `UserPolicy` (permission-only, in the current tenant): `view_any` (`users.view`) guards `GET /users`; `impersonate` (`users.impersonate`) guards `POST /users/{user}/impersonation`. The sidebar's Users item and the Impersonate buttons follow the shared `can_view_users` and page `can_impersonate` flags.
    - [x] The `permissions` seeder assigns every tenant's Admin role to every platform admin.
    - [x] Creating an organization on the platform creates its Admin role.
    - [x] Roles page (`/roles`, `roles.manage`): create, rename, change permissions, deactivate/reactivate; platform admins delete. The Admin role is locked. Removed permissions are deactivated, not deleted.
    - [x] User access page (`/users/{user}/access`, `users.manage_access`): assign roles and grant permissions directly with an optional expiry, change the expiry, deactivate/reactivate; platform admins delete. Shows what the user can do right now.
    - [x] Tenant permissions (`tenant_permissions`, soft-deleted): platform admins choose which permissions each organization may use, on `/platform/tenants`, and can copy another organization's set. A permission the organization isn't allowed stops working there, even through existing roles and grants, and the Roles and Access pages only offer allowed ones. The `permissions` seeder allows everything to organizations never configured. Platform admins hold every permission in every organization, whatever it is allowed.
    - [x] Roles can be duplicated (`POST /roles/{role}/copies`) as "Copy of …", keeping only permissions still allowed.
    - [x] Organizations CRUD on `/platform/tenants`: search by name, slug or domain; create (with its allowed permissions, all ticked by default, and its Admin role); rename or move to another domain; delete only when it has no members, documents or signatures, which also deletes its roles, grants and allowances and detaches its impersonation logs. The All users page filters by organization.
- [x] Platform admin (`/platform/users`, on `PLATFORM_DOMAIN`, platform admins only): every user across tenants; edit name/email/platform admin; disable sign-in (ends sessions, blocks login); send a password reset link that opens on the user's first organization's domain; add to or remove from organizations; manage roles and direct permissions in each organization; impersonate in any of their organizations through a single-use, one-minute handoff link, and stopping signs the admin out there and returns them to the platform. Platform admins on a tenant domain get a "Platform admin" sidebar link.
- [x] Self-service "forgot password" page (`/forgot-password`): sends a link only to someone who may sign in at that domain (a member there, or a platform admin on the platform domain), and the link only works at such a domain. The same answer either way, rate limited per IP. Admins are told why instead of getting a link that wouldn't work (disabled account, or no organization).
- [x] Organization user management (`users.manage`): add people (new accounts get a set-your-password email; existing accounts just join), edit name/email and send password resets for accounts that belong to this organization alone, and remove members, which deactivates their roles and grants there.
- [x] Removing someone on the platform (`DELETE /platform/memberships/{id}`) deactivates their roles and grants there, like the organization's Remove does (`TenantUser::remove`).
    - [x] Send `can` flags with list items, computed from the same policies the actions are authorized by: workflows (`update` from `DocumentWorkflowPolicy::update`, `download` from `DocumentPolicy::download`) on the Workflows, organization Workflows and Dashboard lists; documents (`download`) on the organization Documents list; members (`update` from `UserPolicy::update_member`) on the Users page, besides its `impersonation_refusal`. State rules answered with `409` (already started, protected role, removing yourself) stay as facts on the item.
- [x] Log out (`POST /logout`) from the user menu in the header.
- [x] Workflow approvals page (`/workflows/{document_workflow}/approvals`): each level as a timeline with its approvers' decisions, dates and rejection reasons, an overall progress summary, and the audit-log history. Linked from the workflows list.
- [x] Signatures page (`/signatures`): waiting, upcoming, and completed requests for the signed-in user, with their boxes and levels.
    - [x] Upload a PNG signature: `POST /signatures/upload/start` hands out a presigned PUT, the RustFS webhook dispatches `SignatureUploaded`, and a queued listener checks it's a PNG of 1 MB or less before linking it in `user_signature_documents` (replacing soft-deletes the previous link). A bad file is deleted and the uploader gets an error notification; `SignatureProcessed` tells the page either way.
    - [x] Draw a signature: the Draw button opens a pad (mouse, finger or pen, with undo and clear). The drawing is cropped, enlarged and saved as a transparent PNG through the same upload and checks as an uploaded one.
    - [x] Review-and-sign flow: see "Review and sign" under the workflow engine below.
- [x] Settings and Folders pages. Settings: people change their own name (`PATCH /settings/profile`) and password (`PUT /settings/password`, with their current one; other sessions are signed out). Their own email can't be changed there; admins still can on the Users pages.
- [x] Users page (`/users`): the organization's members, searchable, with impersonation (`POST /users/{user}/impersonation`, `DELETE /impersonation`) and a banner to switch back.
    - [x] Authorize impersonation: besides `users.impersonate`, impersonating must never gain the impersonator anything (`UserPolicy::impersonate_member`, `User::impersonation_refusal`). Only platform admins can impersonate platform admins, and nobody can impersonate someone holding a permission they don't hold. The Users page greys out the Impersonate button with the reason.
    - [x] Record every request made while impersonating in `impersonation_logs` (`log_impersonation` middleware on the Web and Platform groups).
    - [x] `document_workflow_audit_logs.impersonator_id`, filled from the request context by the model's `creating` hook; shown in the approvals history.
    - [x] `forbid_impersonation` route middleware is the only place impersonation rules are enforced (no client checks): on starting an impersonation, signature upload, and workflow decisions. It allows them when `APP_ENV=local`, so they can be tested by impersonating.
    - [x] Pages to review impersonation logs, filterable by person and path: `/organization/impersonation-logs` for the organization's own (needs `impersonation_logs.view`), and `/platform/impersonation-logs` for platform admins, across every organization and filterable by it.

### Organization administration

- [x] Organization documents page (`/organization/documents`, `documents.view_any`, `DocumentPolicy::view_any`): every document in the organization with its owner (name and email), filterable by owner and filename. Downloads follow `documents.download_any`, or the viewer's own uploads.
- [x] Organization workflows page (`/organization/workflows`, `workflows.view_any`, `DocumentWorkflowPolicy::view_any`): every workflow with its owner first, filterable by status, owner and search; read-only (no draft actions). `workflows.view_any` also opens any workflow's approvals page (`DocumentWorkflowPolicy::view`). Both pages sit in the sidebar's Organization group with the Organization overview.
- [x] Folders (`/folders`, `/folders/{folder}`): anyone makes private folders (soft-deleted). A document can be in many folders (`folder_documents`, soft-deleted when taken out; filing again adds a new row). Everyone who can see a folder sees its documents and can download them (`DocumentPolicy::download` checks `Folder::shares_document_with`). Only the owner renames, deletes, files documents (their own uploads, or any with `documents.view_any`) and shares it (`PUT /folders/{folder}/sharing`): with other members (no permission needed), with the whole organization (`folders.share_organization`), or with the groups an admin allowed them (see below). Losing a permission or grant keeps existing shares; taking them off needs nothing.
    - [x] User groups (`/groups`, `groups.manage`, soft-deleted): a name, members (`group_members`), and the people allowed to share with the group (`group_share_grants`; those who manage groups may share with any). Deleted groups grant nothing. Leaving an organization removes the person from its groups, their grants, and folders shared with them personally.
    - [ ] Let people see who else a shared folder is shared with (only the owner sees it now).
    - [x] File into folders from the Documents page: "Add to folder" (`POST /documents/{document}/folders`) files a document in any of the user's own folders; taking it out is done from the folder.
- [x] Document properties (`GET /documents/{document}/properties`, for anyone who may download it): details, workflow counts by status with each workflow (linked when the viewer may open it), and the folders it's in that the viewer can see. A drawer from the Documents page's "Properties" action.
- [x] Workflow properties (`GET /workflows/{document_workflow}/properties`, for anyone who may open its approvals): document, creator and dates, whether the signed copy exists, counts of signatories, boxes, comments and recall requests, and the levels as the approvals timeline. A drawer from the Workflows page's "Properties" action.
- [x] Organization page (`/organization`, `organization.manage`, `TenantPolicy::manage`; in the sidebar for holders): the organization's details, figures (members, documents, workflows in progress and approved, active roles), allowed permissions, and its logo. The logo is uploaded or removed there (`POST`/`DELETE /organization/logo`) or by platform admins from the Organizations page (`/platform/tenants/{tenant}/logo`): an `image` of 1 MB or less, no SVG, stored as a `logo` document linked by `tenants.logo_document_id` (a composite FK, so it must be the organization's own document); a replaced or removed logo's document is soft-deleted. `GET /organization/logo` serves it publicly for the login page and header.
- [x] Protected roles (`roles.protected`; every organization's Admin role, backfilled): can't be renamed, changed, deactivated or deleted (`409`), and always keep a holder: deactivating, deleting or setting an expiry on the last active holder's assignment, or removing that holder from the organization (on the tenant or the platform), is refused. Platform admins don't count as holders. Copies of a protected role are ordinary roles. Platform admins protect any active role, or lift a role's protection, from the organization's Roles page (`POST`/`DELETE /roles/{role}/protection`) or from the Roles drawer on `/platform/tenants` (`POST`/`DELETE /platform/roles/{role}/protection`). The Admin role grants exactly the permissions the organization is allowed, and is re-synced whenever they change (editing, copying, creating the organization, the `permissions` seeder).
    - [x] A way for platform admins to protect or unprotect other roles: the Roles page menu and the Roles drawer on `/platform/tenants`, described above.
- [x] Login page shows whose application it is: the organization at the hostname, with its name and logo.
- [ ] Bulk user upload from a CSV.
- [x] Stalled uploads (`CheckStaleUploads`, every five minutes on the scheduler): uploads still unfinished five minutes after they started are looked for in storage. A file that's there is checked and completed as the webhook would have (`uploads::finish`, shared with the webhook); a missing one counts an attempt (`documents.upload_check_attempts`), and after 3 the document is soft-deleted and the uploader gets an "Upload failed" notification (`NotificationType::UploadFailed`, in-app and email). Runs as the `scheduler` service in production and `dev:schedule` locally.
- [x] Telegram ops group: a daily heartbeat (`SendHeartbeat`, hourly with `ops::is_heartbeat_hour` picking `OPS_HEARTBEAT_HOUR` in `OPS_TIMEZONE`) and alerts (`ops::check_health` in the scheduler every five minutes: failed jobs, a stuck queue; once an hour per problem), each in its own topic and headed with the app and environment. `ops:test` sends both now. Platform-only flags: `telegram` (the whole integration; off sends nothing, on opts no organization in) and `ops_telegram` (the ops group only). Switched with `feature:enable` / `feature:disable` / `feature:list` or the Features page.
- [x] Per-organization feature flags: `Tenant` is a feature scope (`ScopeKey("Tenant", id)`), switched with `feature:enable|disable <name> --tenant <slug>` and listed with `feature:list --tenant <slug>`. The first organization flag is `telegram_notifications`, for Telegram notifications; each organization opts in on its own, the platform's included, with no platform switch above it. The Organizations page has a **Features** row action with a drawer of that organization's switches.
- [x] Platform **Features** page (`/platform/features`): switches for app-wide flags and, per organization, a table of organizations; each shows who last switched it and when, with the 20 latest changes below. Every switch (page or console) is recorded in `feature_changes` through `features::switch`.
- [x] Telegram as a notification channel: members connect under Settings → Telegram (username, Start on the bot through a link carrying a one-time token, 6-digit code from the bot), stored in `telegram_accounts` with the Telegram user id, chat id and username. Starts are found by reading `getUpdates` without consuming it, so servers sharing the bot and `telegram:setup` all still see them. Telegram is a channel only while the platform's `telegram` flag is on, the organization's `telegram_notifications` is on and the member connected; messages are queued (`SendTelegramNotification`) and name the organization under the usual header.
- [x] PDF validation on upload: check the file really is a PDF, and enforce a file size limit.
    - The limit is the platform setting `max_pdf_upload_mb` (default 25, 1–1024), sent to the upload form.
    - Starting an upload refuses (`422`) anything but a `.pdf` of `application/pdf`, empty files, and files over the limit, by their declared size. The browser checks the same first.
    - Storage can't enforce the declared size, so the webhook measures the real file, then opens it with lopdf: it must have the `%PDF-` header, parse, open without a password and have a page. Otherwise the document is soft-deleted, the file is deleted from storage, the uploader gets an "Upload refused" message saying why, and `DocumentRefused` refreshes document lists.
- [ ] `tenant_configs`: per-organization limits and plan, such as seats, subscription, and the number of documents that can be uploaded per term.
- [x] Creating an organization can also name its first admin (optional): a new account (name needed) is emailed a set-password link on the organization's domain; an existing account just joins. Either way they become a member holding the Admin role.
- [x] `dynamic_configs`: arbitrary feature settings, configurable for the platform and for each organization. Keys are declared in code (`ConfigKey`, `PlatformConfigKey`) with a type (text, on/off, number or JSON object) and a default; values are checked against the type when saved. Organizations edit theirs on `/organization` (needs `organization.manage`), platform admins edit the platform's on `/platform/settings`. Stored in `dynamic_tenant_configs` and `dynamic_platform_configs`.
- [x] Organization notification settings (`tenant_notification_settings`, `/organization/notifications`, `notifications.manage`): each notification on each channel is on or off, and members may change it or not (the four states). See Email and in-app notifications.
- [x] Member notification choices (`user_notification_settings`, the Notifications tab in Settings), where the organization allows them.

### Workflow schema and models

- [x] Migrations for workflow tables (sections 3–8), `user_signature_documents`, and `document_workflow_audit_logs`.
- [x] Models, relationships, and factories for every workflow table.
- [x] Partial unique index: one ongoing workflow per document (section 3). `document_workflows_one_ongoing_per_document` covers draft, pending, recall-pending and approved workflows that aren't discarded; creating answers `409` if it trips.
- [ ] `CHECK` constraints: `max_level > 0`, `current_level` range, `level > 0`, `page > 0`, coordinate ranges (sections 3, 4, 6).
- [x] Unique `(document_workflow_id, level)` among levels that aren't removed (`document_workflow_levels_unique_level`).
- [ ] Partial unique `(document_workflow_level_id, user_id)` for active participants; preserve rows and use soft deletion instead of physical deletion.
- [x] Typed enums for workflow, level, participant, recall, and field statuses/types (`#[derive(Enum)]`, next to each model).
- [ ] Model participant removal/addition fields and behavior, preserving decisions and audit history while allowing mid-flow removal and re-addition.
- [ ] Define and enforce participant removal rules: at least one active participant remains; completed decisions stay in history.

### Workflow state machine

- [x] Represent transitions as typed states/actions: `WorkflowAction` and `WorkflowStatus::allowed_actions`, the one table of what each status allows, keyed on the `status` column (the audit log is the history, not the state). Targets aren't in the table, since some depend on the outcome (an approval may finish the level, the workflow, or neither).
- [x] Separate valid transitions from current eligibility: the table says what the status allows; policies say who may. Handlers call `workflow.ensure_allows(action)` (`409` with a message from the table) beside `authorize`, and the `can` flags combine both, so the UI never checks the status itself.
- [ ] Add named guards for permissions, active level, active participant membership, and workflow/document state.
- [x] Re-check eligibility inside the write transaction, not only when rendering UI actions: start and decide check the table on the row they lock.
- [ ] Lock the workflow, active level, and relevant participants in the same transaction for decisions, recalls, and participant changes. Decisions lock the workflow row, which every writer takes first, so its levels and participants need no locks of their own; recalls do the same; participant changes must when they land.
- [ ] Write actor and transition metadata to the append-only audit log for every workflow action.
    - [x] Each audit entry keeps the actor's and impersonator's name and email and the organization's name and domain as they were (`actor_name`, `actor_email`, `impersonator_*`, `tenant_name`, `tenant_domain`), filled in by its creating hook; participants keep `decided_name` and `decided_email` from their decision. The approvals page and the signed PDF's audit trail read these, so a later rename or email change doesn't rewrite history.
- [ ] Add concurrency tests for simultaneous decisions, duplicate workflow starts, participant removal/re-addition races, recall races, and completion races. `#[laravel::test]` runs each test in one uncommitted transaction on one connection, so concurrent calls there run one after another and pass with or without locks; so they live in `laravel dev:workflow-races` instead, which commits each call on its own connection against the local database and cleans up after. It covers simultaneous decisions (the last two approvals of a level, the same approval twice, an approval and a rejection) duplicate starts, two new workflows for one document, discarding a draft while it starts, a recall and an approval, and two recalls; removing the row locks or the unique index makes it fail. Still to add as those features land: participant removal/re-addition and completion races.
- [ ] Adapt the illustrative Rust state-machine sketch in section 16 to actual Laravel for Rust transaction, model-locking, and query APIs; do not copy framework pseudocode blindly.

### Tenant isolation and deployment

- [x] Decide which tenant-owned tables carry `tenant_id` directly and document why: every document and workflow table (see "Schema as built"); `users`, `tenant_users`, cache, and job tables stay global.
- [x] Add `tenant_id` to tenant-owned workflow tables, with composite foreign keys so a child can never disagree with its parent's tenant.
- [ ] If users may belong to only one tenant, enforce it in the database with a unique constraint on `tenant_users.user_id` and reject cross-tenant membership in application logic. Keep platform-admin identities/roles distinct as appropriate.
- [x] Ensure hostname-to-tenant resolution uses configured domains; do not trust arbitrary client-supplied host or forwarded headers. The app answers only the platform domain, its subdomains and `TRUSTED_EXTERNAL_DOMAINS` (`trust_hosts` in `src/app.rs`), and an organization is found by its stored domain (`Tenant::for_host`), never by a header naming it.
- [x] Configure trusted proxy headers and ensure the origin cannot be reached to bypass proxy/firewall policy. Forwarded headers are trusted only from `TRUSTED_PROXIES` (Traefik's Docker network, `172.30.0.0/24`, in production), and the production app container publishes no ports, so it's reachable only through Traefik.
- [x] Test cross-tenant access for document/workflow routes, downloads, recalls, roles, grants, users, lists, notification reads and the documents broadcast channel (`tests/tenant_isolation.rs`).
- [x] Storage keys, queued jobs and the upload webhook need no cross-tenant tests: keys are generated server-side (`documents/{id}`), uploads use a presigned URL for that key only, the webhook is API-key protected and takes the tenant from the stored document, and jobs read the tenant from database rows.
- [x] Production-like deployment on one server: `Dockerfile`, `infra/production/` (Compose with Traefik + Cloudflare wildcard certificate, app, queue, Reverb, Postgres, RustFS), `deploy.sh`, `platform:admin`, trusted hosts for the internal webhook name.
- [x] Production email: `mail:test` command, `setup` warns about local mailers in production, README covers Resend and SES.
- [ ] Document shared-service deployment (shared app/database, tenant-specific hostnames and optional IP allowlists) separately from dedicated per-customer instances/databases.
- [ ] Define backup/restore, migration, retention, support, and security-update policy for hosted and dedicated deployments.

### Workflow features

- [x] Signature placement UI (PDF rendering, field placement, signatory picker).
- [x] Persist the workflow builder as a `draft` workflow with levels, participants, and fields (`POST /documents/{document}/workflows`, `PUT /workflows/{document_workflow}/fields`).
- [x] Edit a draft's name, levels, and signatories from the documents list (`GET`/`PUT /workflows/{document_workflow}`); signatories who stay keep their placed boxes.
- [x] Discard a draft workflow: `DELETE /workflows/{document_workflow}`, for its creator, from the documents and workflows lists. The draft is soft-deleted with a `workflow.discarded` audit entry, its pages answer `404`, and the document is free for a new workflow.
- [x] `signature_placement_page` loads the real workflow and document (`/workflows/{document_workflow}/signature-placement`).
- [x] Start a workflow (`POST /workflows/{document_workflow}/start`): under a row lock, re-checks the draft is ready, moves it `draft` → `pending`, activates level 1, snapshots `original_document_sha256`, writes a `workflow.started` audit row, and notifies level 1's signatories and the owner over Reverb after commit. Start buttons on the documents list and placement page.
    - [x] Email notifications for workflow start (section 9): `signature_requested`, through `notify`.
- [x] Approve/reject decisions, progress levels, skip later levels on rejection (sections 4, 5): a rejection marks every later level `skipped`, and the level where it stopped stays current.
- [ ] Remove participants during an active flow through soft removal, preserving decisions in audit history.
- [ ] Re-add removed participants with a fresh `pending` participation where permitted; do not rewrite historical decisions.
- [x] Recall flows, including `recall_pending` and restoring prior state (section 8). The creator recalls from the approvals page with a reason (`POST /workflows/{id}/recalls`). The organization's recall approval (Organization page, `PUT /organization/recall-policy`) covers nobody, everyone, or selected members; when it covers the requester the workflow waits in `recall_pending` with decisions paused until someone holding `workflows.decide_recalls` approves or refuses (`PUT /workflow-recalls/{id}`, not their own request), or the requester withdraws (`DELETE /workflow-recalls/{id}`). Recalling skips levels that never started and keeps earlier decisions. The workflow's `recall_policy` records which way it went.
- [ ] Workflow comments.
- [ ] Audit entries for every workflow action.
- [x] Email and in-app notifications (section 12).
    - [x] Types in code (`NotificationType`): `signature_requested` (a workflow starts or reaches your level), `workflow_approved`, `workflow_rejected`, `signed_copy_ready`. Channels: `in_app` and `email`.
    - [x] Three levels, per type and channel: the platform (`platform_notification_settings`, `/platform/notifications`) sets on/off and whether organizations may change it; the organization (`tenant_notification_settings`) the same for its members; a member (`user_notification_settings`) chooses where allowed. A missing row inherits; the first level that allows no changes decides; with nothing set everything is on and changeable. Choices below a level that stopped allowing changes are kept but ignored.
    - [x] `notifications::notify(tenant_id, user_ids, notification)` resolves each person's channels and records every delivery, sent or skipped and by whose setting, in `notification_deliveries`. In a transaction it all waits for the commit.
    - [x] In-app: sent deliveries are the inbox. The header bell shows the unread count (shared `unread_notifications`) and the latest few (`GET /notifications/recent`); `InboxNotificationArrived` on `users.{id}` bumps it live and shows a toast; `POST /notification-reads` marks one or all read; `/notifications` lists them all.
    - [x] Email: `NotificationEmail` (`mail/notification.html`), queued, linking to the organization's domain. Locally it goes to Mailpit (`MAIL_MAILER=mailpit`, `http://localhost:8025`); production still needs a real mailer.
    - [x] Seeing what was sent: the organization's and the platform's Notifications pages filter by person, channel and type (and a user's page links there); members' inbox switches between in-app, emailed and both.
    - [x] The organization's and the platform's Notifications pages list what was sent or skipped.
    - [x] `laravel settings:defaults` stores the built-in defaults as rows: platform notification settings and platform config keys, plus each organization's config keys with `--tenants`. It fills in only what's missing unless `--force`. It never writes organization or member notification rows, since those would block later platform changes.
    - [x] Recalls: `recall_requested` (to deciders), `recall_decided` (to the requester), `workflow_recalled` (to every signatory).
    - [ ] More types as their features land: level activated for the creator, cancellation, participant removal, comments.
    - [ ] SMS as a channel, once there's a reason (the framework's `log` SMS sender works the same way).
- [ ] Workflow eligibility rules, including no new workflow after `approved` (section 10).
- [x] Review and sign: `GET /workflows/{document_workflow}/review` (the PDF with the signatory's boxes and their saved signature) and `POST /workflows/{document_workflow}/decision` (approve or reject with a reason). The generic flow in `workflows/approval/` records the decision, completes the level once everyone in it approved, activates the next level or approves the workflow, and notifies; each workflow type supplies its own review data and approval step (`approval/electronic_signature.rs` records the saved signature and its hash on the participant).
- [x] Dashboard (`/`): counts for waiting signatures, the user's workflows in progress, drafts and approvals this month; the oldest waiting requests, the user's running workflows with their progress, recent activity on workflows they started or sign in (with impersonators shown), their recent uploads, and a prompt to save a signature.
- [x] Signing output: when a workflow is approved, `WorkflowApproved` is dispatched after the commit and the queued `make_signed_copy` listener runs `signing::sign`. It checks the original against its recorded SHA-256 and each signatory's image against the hash recorded when they approved, then stamps the image into their signature and initials boxes and the day they signed into date boxes (`signing::stamp`, honouring each page's crop box and `/Rotate`, the page's own content kept intact). The copy is a new `signed` document with its SHA-256, linked as the workflow's `signed_document_id`/`signed_document_sha256`, with a `workflow.signed_document_created` audit entry; it's made once, and the original is never changed. After the signed pages come audit-trail pages (`signing::audit_trail`): the workflow, the original with its SHA-256, each level's signatories with their decision and signature hash, and every audit-log event oldest first, with impersonators, levels and rejection reasons; footers number the trail's pages, and the copy's SHA-256 covers them. The workflows lists put "Download signed PDF" first once it exists. The approvals page shows it with its hash and a download (`GET /workflows/{document_workflow}/signed-document/download-link`, for whoever may download the original).
    - [ ] Text boxes stay empty: nothing records what a signatory typed yet.
    - [x] Retry making the signed copy when the queued listener gave up: a Retry button on the approvals page (`POST /workflows/{id}/signed-document`), for the workflow's creator or anyone with `electronic_signatures.retry`. It runs `signing::sign` right away and flashes the outcome; `409` if the workflow isn't approved or the copy already exists.
- [ ] Document deactivation (tenant) and deletion (platform), including ongoing workflow handling (section 2).

## 1. Overview

Paperless will support generic document workflows, with `electronic_signature` as the first workflow type. A document can have multiple workflow executions over its lifetime, but only **one ongoing workflow at a time**. Workflow history must be preserved. Rejected, recalled, and cancelled workflows do not prevent a new workflow; an approved workflow permanently prevents another workflow from starting against the same document.

### Database structure

```text
tenants
  └── documents
        ├── document_workflows                (original_document_id, signed_document_id, tenant_id)
        │     ├── document_workflow_levels
        │     │     └── document_workflow_participants
        │     │            └── document_workflow_fields
        │     ├── document_workflow_comments
        │     ├── document_workflow_recalls
        │     └── document_workflow_audit_logs
        ├── deactivated_at
        └── deleted_at

users
  ├── tenant_users
  ├── user_signature_documents
  └── workflow participation/comments/recalls/audit actor references
```

### Schema as built

Treat migrations in `database/migrations/` as the source of truth. Deliberate differences from this design include:

- User foreign keys end in `_user_id`; `document_workflows.document_id` is `original_document_id`.
- Every document and workflow table carries `tenant_id` (`document_workflows`, levels, participants, fields, comments, recalls, audit logs, `user_signature_documents`). Each references its parent by `(parent_id, tenant_id)` → `(id, tenant_id)`, so the database rejects a row whose tenant differs from its parent's. Model `creating` hooks copy `tenant_id` from the parent when it isn't set.
- Signed output uses `signed_document_id` / `signed_document_sha256` and `original_document_sha256`.
- Recall restoration uses `previous_workflow_status` / `previous_current_level`; recall tracking uses `recalled_at` / `recalled_by_user_id`.
- Soft deletion columns exist on workflows, levels, participants, fields, and comments; workflows also have deactivation columns.
- Fields have `scale DECIMAL(5,2)`, default `1.00`.
- `user_signature_documents` stores reusable signature images; participants reference the chosen document and its hash.
- Audit logs are append-only (`created_at` only), with `actor_type`, `action`, optional polymorphic subject, and JSON metadata.

Use UUID primary/foreign keys and timezone-aware timestamps (`TIMESTAMPTZ`) consistently with the project schema.

---

# 2. Existing Table Changes

## `documents`

Add `deactivated_at TIMESTAMPTZ NULL` and `deleted_at TIMESTAMPTZ NULL`.

- Tenant users with the right permission may deactivate documents; normal tenant listings exclude them. Tenant administrators may be allowed to restore them.
- Deactivation does not erase workflow history.
- Platform administrators alone may delete; platform-deleted documents are excluded from normal queries and cannot be restored by tenant users.
- Preserve audit/workflow history according to retention policy. Physical deletion, if ever required, is a separate retention operation.
- Normal tenant queries exclude rows where either timestamp is set:

```sql
WHERE documents.deactivated_at IS NULL
  AND documents.deleted_at IS NULL
```

Platform screens may explicitly include inactive documents. Ongoing workflows must be recalled/cancelled before tenant deactivation; platform deletion must explicitly handle active workflows.

---

# 3. `document_workflows`

One row represents one execution of a workflow against a document.

| Column                     | Type        | Nullable | Description                                                                      |
| -------------------------- | ----------- | -------- | -------------------------------------------------------------------------------- |
| `id`                       | UUID        | No       | Primary key                                                                      |
| `document_id`              | UUID        | No       | FK to `documents.id` (implemented as `original_document_id`)                     |
| `created_by`               | UUID        | No       | FK to `users.id`; workflow owner/initiator (implemented as `created_by_user_id`) |
| `type`                     | VARCHAR     | No       | e.g. `electronic_signature`                                                      |
| `status`                   | VARCHAR     | No       | Workflow status                                                                  |
| `max_level`                | SMALLINT    | No       | Configured approval level count                                                  |
| `current_level`            | SMALLINT    | Yes      | Active level                                                                     |
| `recall_policy`            | VARCHAR     | No       | `owner`, `permission`, or `approval`                                             |
| `started_at`               | TIMESTAMPTZ | Yes      | Start time                                                                       |
| `completed_at`             | TIMESTAMPTZ | Yes      | Terminal-state time                                                              |
| `created_at`, `updated_at` | TIMESTAMPTZ | No       | Timestamps                                                                       |

Statuses: `draft`, `pending`, `recall_pending`, `approved`, `rejected`, `recalled`, `cancelled`.

Constraints/indexes:

- `max_level > 0`.
- `current_level IS NULL OR current_level BETWEEN 1 AND max_level`.
- Index `(document_id, status)` and `(created_by, status)`.
- Only one ongoing workflow per document. Suggested PostgreSQL partial unique index:

```sql
CREATE UNIQUE INDEX document_workflows_one_active_per_document
ON document_workflows (document_id)
WHERE status IN ('draft', 'pending', 'recall_pending');
```

Application logic must also prevent new workflows for a document with a prior approved workflow. Retaining `max_level` provides a snapshot of configured levels.

Recall policies: `owner` permits direct owner recall; `permission` requires the relevant permission; `approval` requires an eligible approver.

---

# 4. `document_workflow_levels`

Sequential approval stages. Fields include `id`, `document_workflow_id`, positive `level`, optional `name`, `status`, activation/completion timestamps, and created/updated timestamps. Level status is `pending`, `active`, `approved`, or `skipped`.

Constraints: unique `(document_workflow_id, level)`, `level > 0`, and index `(document_workflow_id, status)`.

- Levels execute sequentially.
- All active participants in a level must approve before progression.
- Any active participant rejection rejects the workflow and skips subsequent levels.
- Preserve prior approvals.
- Participant removal must not progress a level unless all remaining active participants have approved; enforce the rule atomically.

---

# 5. `document_workflow_participants`

A participant belongs to one workflow level. A user in multiple levels has a separate participation per level. Fields include `id`, `document_workflow_level_id`, `user_id`, `status`, `decision_at`, `rejection_reason`, `deleted_at`/`deleted_by_user_id`, and timestamps.

Constraints/indexes:

- Partial unique `(document_workflow_level_id, user_id)` for active rows, not a global unique constraint.
- Indexes `(user_id, status)`, `(document_workflow_level_id, status)`, and `(document_workflow_level_id, deleted_at)`.

```sql
CREATE UNIQUE INDEX document_workflow_participants_one_active_user
ON document_workflow_participants (document_workflow_level_id, user_id)
WHERE deleted_at IS NULL;
```

This permits removal and later re-addition while preventing duplicate active memberships.

- Multiple active participants may belong to a level; all active participants at its active level must approve before progression.
- Any active participant rejection terminates the workflow; later-level participants are skipped.
- Soft-remove participants during a flow; preserve the row and decisions.
- Re-add only when allowed; create a new participation with fresh `pending` status or safely reactivate without overwriting prior decisions. Audit the operation.
- A running level must retain at least one active participant. Reject removal/reconfiguration that leaves it empty.
- Removal must not erase or change a completed decision or silently advance a level.
- Explicitly define field-placement lifecycle for removed participants; never overwrite completed values/signature artifacts.

---

# 6. `document_workflow_fields`

Stores placement/configuration, not completed signature actions. Fields belong to participants and support signature, initials, date, text, and future field types. Columns include `id`, `document_workflow_participant_id`, `type`, `page`, normalized `x`, `y`, `width`, `height`, `rotation`, `required`, and timestamps.

Constraints: `page > 0`; `x,y` in `[0,1]`; `width,height` in `(0,1]`; `rotation` defaults to 0; index on participant ID. Coordinates are normalized against PDF page dimensions, independent of browser viewport. Store submitted values and artifacts separately; never overwrite placement configuration on submission.

---

# 7. `document_workflow_comments`

Comments belong to a workflow. Store `id`, `document_workflow_id`, `user_id`, `body`, and timestamps. Index `(document_workflow_id, created_at)` and `(user_id)`. Owners and eligible participants may comment after authorization; comments are distinct from decision/rejection reasons.

---

# 8. `document_workflow_recalls`

Separate recall records preserve attempts/outcomes. Store workflow ID, requester, reason, status (`pending`, `approved`, `rejected`, `cancelled`), reviewer, review time/comment, completion time, and timestamps. Index workflow/status, requester/status, and reviewer.

- Apply the workflow's recall policy.
- Pending authorization sets workflow status `recall_pending`; approval sets it to `recalled`.
- Rejected recall restores the previous active state.
- Notify owner, participants, and relevant approvers.
- Do not silently recall a completed approved workflow; reversal/supersession is a separate operation.

---

# 9. Workflow Lifecycle

```text
draft -> pending
           ├─ all required active participants approve -> approved
           ├─ any active participant rejects ----------> rejected
           ├─ permitted direct recall -----------------> recalled
           ├─ recall needs authorization --------------> recall_pending
           │                                               ├─ approved -> recalled
           │                                               └─ rejected -> previous active state
           └─ permitted cancellation ------------------> cancelled
```

Participant removal/re-addition are typed, audited configuration actions; they do not erase prior decisions or independently create a terminal workflow state. A recall does not erase earlier approvals.

---

# 10. Document Workflow Eligibility

| Existing workflow state              | Can start another? |
| ------------------------------------ | ------------------ |
| No previous workflow                 | Yes                |
| `draft`, `pending`, `recall_pending` | No                 |
| `approved`                           | No                 |
| `rejected`, `recalled`, `cancelled`  | Yes                |

The partial unique index enforces one ongoing workflow under concurrency; application logic enforces the approved-document restriction. To re-approve, create a new document version or derived document.

---

# 11. Document List Behaviour

Expose ongoing-workflow count per document (0 or 1) and optionally active workflow ID/status. Ongoing states: `draft`, `pending`, `recall_pending`.

```sql
SELECT documents.*, COUNT(document_workflows.id) AS ongoing_workflows_count
FROM documents
LEFT JOIN document_workflows
    ON document_workflows.document_id = documents.id
    AND document_workflows.status IN ('draft', 'pending', 'recall_pending')
WHERE documents.deactivated_at IS NULL
  AND documents.deleted_at IS NULL
GROUP BY documents.id;
```

Show an appropriate badge for no workflow, draft, pending, recall pending, approved, rejected, recalled, or cancelled. Active badges link to workflow detail; history can be shown separately.

---

# 12. Notifications

Send both email and in-app notifications for workflow start, level activation, participant decisions, workflow completion, recall lifecycle, cancellation, and participant removal/re-addition. Notify relevant participants and the workflow owner. Email links to Paperless; it is not the sole record of a decision.

---

# 13. Important Implementation Considerations

1. **Tenant isolation:** Scope workflow, document, participant, comment, and recall access to the correct tenant. Enforce in application queries and, where practical, database constraints.
2. **Authorization:** Only owners/eligible participants access a workflow; check recall policy and permissions.
3. **Audit history:** Preserve workflow executions and participant decisions; avoid destructive history updates.
4. **Signature output:** Keep original PDF immutable; store signed output separately with an integrity hash such as SHA-256.
5. **Signature meaning:** A signature image is an electronic signature representation, not automatically a cryptographic digital signature.
6. **Completed values:** Add a separate persistence model for submitted field values/signature artifacts; placement rows remain definitions.
7. **Recall rejection:** Define exact restoration of the previous active state.
8. **Draft lifecycle:** Decide expiry/retention. Drafts count as ongoing workflows.
9. **Workflow configuration:** Once started, levels, participants, and placements are immutable except through explicitly audited operations.
10. **Participant removal:** Soft-remove; retain decisions. Partial unique index applies only to active `(level, user)` membership. Re-add without rewriting historical decisions.
11. **Participant eligibility:** Lock workflow/level; re-check active membership and level status; require at least one active participant; re-evaluate progression atomically.
12. **State machine:** Use typed states/actions and named DB-backed guards. Static rules determine possible actions; guards determine actor/data eligibility. Re-check during the write transaction.
13. **Deactivation/deletion:** Define effects on ongoing workflows.
14. **Foreign keys:** Confirm `ON DELETE`; prevent accidental cascades from erasing history.
15. **Database constraints:** Validate enum values, coordinate ranges, uniqueness, and tenant ownership; application validation alone is insufficient for concurrency-sensitive rules.
16. **Concurrency:** Test simultaneous decisions, duplicate starts, participant removal/re-addition, recall, and completion races. Use row locks and database constraints together.

---

## 14. Future Considerations

- Additional workflow and interactive PDF field types.
- ~~Signature/initials images in user profiles.~~ Schema added as `user_signature_documents`.
- Completed signature values/artifacts, document versioning/supersession, advanced recall rules, workflow templates, and configurable notification preferences.
- ~~Detailed audit events.~~ Schema added as `document_workflow_audit_logs`; writing events remains to do.

## 15. Notes

Completed signature submissions should have their own persistence model. This keeps placement instructions intact and provides an audit trail of what each participant actually submitted.

---

## 16. State Machine Implementation Sketch (Illustrative)

This is a design sketch, not framework-ready code. Keep the pure transition definition separate from async database eligibility checks, and adapt transaction/query APIs to the installed Laravel for Rust version. The UI can use available actions for presentation, but every command must re-check authorization and eligibility inside its transaction.

### Typed state and action

```rust
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkflowStatus {
    Draft,
    Pending,
    RecallPending,
    Approved,
    Rejected,
    Recalled,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkflowAction {
    Start,
    Approve,
    Reject,
    RequestRecall,
    ApproveRecall,
    RejectRecall,
    Cancel,
    RemoveParticipant,
    AddParticipant,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Transition {
    pub from: WorkflowStatus,
    pub action: WorkflowAction,
    pub to: WorkflowStatus,
}

const TRANSITIONS: &[Transition] = &[
    Transition { from: WorkflowStatus::Draft, action: WorkflowAction::Start, to: WorkflowStatus::Pending },
    Transition { from: WorkflowStatus::Pending, action: WorkflowAction::Approve, to: WorkflowStatus::Pending },
    Transition { from: WorkflowStatus::Pending, action: WorkflowAction::Reject, to: WorkflowStatus::Rejected },
    Transition { from: WorkflowStatus::Pending, action: WorkflowAction::RequestRecall, to: WorkflowStatus::RecallPending },
    Transition { from: WorkflowStatus::RecallPending, action: WorkflowAction::ApproveRecall, to: WorkflowStatus::Recalled },
    Transition { from: WorkflowStatus::RecallPending, action: WorkflowAction::RejectRecall, to: WorkflowStatus::Pending },
];

fn transition_for(from: WorkflowStatus, action: WorkflowAction) -> Option<Transition> {
    TRANSITIONS.iter().copied().find(|t| t.from == from && t.action == action)
}
```

`Approve` may keep the overall workflow `Pending` while a level advances; when the final required level is complete, the domain operation produces `Approved`. Participant add/remove can be modeled as commands with state-specific guards, without pretending they always change the workflow status. The pure transition layer should reject impossible `(state, action)` pairs before querying the database.

### Database-backed eligibility and transactional execution

```rust
async fn perform_action(
    workflow_id: Uuid,
    actor: &User,
    action: WorkflowAction,
) -> Result<(), WorkflowError> {
    database::transaction(|tx| async move {
        // Illustrative only: use the framework's actual row-lock/query APIs.
        let workflow = load_workflow_for_update(tx, workflow_id).await?;
        let transition = transition_for(workflow.status, action)
            .ok_or(WorkflowError::InvalidTransition)?;

        // Guards read the authoritative DB state and actor permissions.
        ensure_actor_may_access_tenant(tx, actor, workflow.tenant_id).await?;
        ensure_action_eligible(tx, actor, &workflow, action).await?;

        // Lock and re-check the relevant level/participant rows before applying
        // an approval, rejection, recall, or participant membership change.
        apply_action_and_progress_levels(tx, actor, &workflow, transition, action).await?;
        append_audit_log(tx, actor, &workflow, action).await?;

        Ok(())
    }).await
}
```

The pseudocode highlights the intended boundary, not the exact framework API. In particular:

- Load the workflow and relevant level/participants under row locks in the same transaction.
- Check tenant scope, actor permission, current status, active participation, and action-specific business data against the locked/current rows.
- Apply participant decision and determine level/workflow progression atomically.
- Insert the audit row in the same transaction; dispatch external notifications after commit (or via an outbox) so failed transactions do not send misleading notifications.
- Treat a UI `available_actions` query as advisory; re-run all guards when executing the command.

### Database-backed guard example

```rust
async fn ensure_can_approve(
    tx: &mut Transaction<'_>,
    actor: &User,
    workflow: &DocumentWorkflow,
) -> Result<(), WorkflowError> {
    if workflow.status != WorkflowStatus::Pending {
        return Err(WorkflowError::ActionNotEligible);
    }

    let level = load_active_level_for_update(tx, workflow.id)
        .await?
        .ok_or(WorkflowError::NoActiveLevel)?;

    let participant = load_active_participant_for_update(tx, level.id, actor.id)
        .await?
        .ok_or(WorkflowError::NotAnActiveParticipant)?;

    if participant.status != ParticipantStatus::Pending {
        return Err(WorkflowError::AlreadyDecided);
    }

    Ok(())
}
```

Keep guards small and named (`ensure_can_start`, `ensure_can_approve`, `ensure_can_remove_participant`, etc.). Test both allowed and denied transitions, stale/concurrent commands, tenant mismatches, and participant removal/re-addition. Avoid putting async DB callbacks directly in a static transition table until there is a concrete need for that additional Rust complexity.

## 17. Async Actions, Processing State, and Real-time Updates

Workflow actions are job types that can run inline (`dispatch_sync`) or on the queue. The domain function and its transaction remain the authority; jobs, Redis flags, and websocket events are delivery and UI mechanisms only.

### Execution model

- Each action is a job that calls a shared domain function with an `ActionContext` (tenant, actor, `source`: http or queue). HTTP and queue paths never duplicate workflow logic.
- Sync dispatch: a failed transaction changes nothing (no state change, no audit row), so the user can safely retry the same action.
- Queued dispatch is used for deferred work: notifications, `GenerateSignedDocument`, event publishing.
- Retry policy is per job. Domain errors (`NotAnActiveParticipant`, `AlreadyDecided`, stale state) are terminal and never retried. Infrastructure errors (deadlock, connection drop, lock contention) are retried. Notification/PDF jobs retry with backoff.
- Queued side effects are dispatched after commit. Any deferred work that must eventually happen (e.g. signed PDF after final approval) is also recorded durably in the same transaction (status column or outbox row) so a lost dispatch is visible and re-runnable.
- `GenerateSignedDocument` is a no-op if the signed output already exists, so a double trigger or retry cannot generate it twice.
- A commit can succeed while the response is lost. Retrying then hits `AlreadyDecided`; show a clear "already applied" message rather than a generic error. Client-generated action IDs (below) can later make replays return the original result.

### HTTP vs websocket responsibilities

- HTTP carries acceptance and immediate rejection: 422 validation, 409 stale version/contention, authorization failures. Inertia forms depend on this.
- The websocket carries outcomes of accepted actions and live updates for other viewers.
- Broadcasts are hints, not the source of truth. A page refresh or reconnect refetch must always rebuild the correct state from the server.

### Processing state (Redis)

- On acceptance, before dispatching the job, set `processing:{tenant_id}:{workflow_id}:{action}` with a TTL slightly longer than the job timeout, then broadcast the pending state.
- Clear the key when the job finishes, on success and on final failure, ideally in job middleware. The TTL is only the safety net for jobs that die without cleaning up.
- Page props and list queries read the key, so refreshes and late joiners render the correct pending state without needing the original broadcast.
- Redis is advisory only. Eligibility is always decided by the database guards, never by the flag.
- TTL expiry means "unknown", not "failed". A failed job writes an explicit failure marker (short-lived key or status column) so the UI shows "failed, retry" rather than silently resetting.

### Client behaviour

- The invoker enters an optimistic pending entry keyed by workflow and action, with a start time and expiry, stored in `sessionStorage` so it survives refresh.
- The entry is cleared by whichever comes first: a matching websocket event (success or failure), a refetch showing the state has changed, or expiry.
- Expiry triggers a refetch and lets the server's answer decide the display; it never silently reverts to idle. If the work is still incomplete, restart the timer or show "taking longer than expected, refresh or retry".
- Other viewers do not hold local pending entries; they render pending state from page props and broadcast events.

### Events

- Finished and failed events go to the whole workflow channel, not only to the invoker, so every viewer leaves the pending state. The invoker is just another subscriber with a local optimistic entry.
- Order on completion: clear the Redis key, then broadcast, so a client that refetches on the event cannot read a stale flag.
- Broadcast outcomes only after the transaction commits; a rolled-back action must never announce anything.
- Events carry a version or timestamp (reuse the model `version`), and clients ignore a stale event (e.g. a late "pending" after "finished").
- Events carry a client-generated action ID where one was supplied, to correlate them with the originating request.
- Channels are private and scoped to tenant (or workflow) membership; keys and channel names are tenant-scoped.
- A reconnect triggers a refetch of the affected item or list.

### Checklist

- [ ] Shared domain function + `ActionContext` (with `source`) for each workflow action; jobs as thin adapters.
- [ ] Typed error split: terminal domain errors vs retryable infrastructure errors, read by each job's retry policy.
- [x] Durable pending marker for deferred work (`signed_document_status` or outbox row), plus a way to re-run stuck jobs. Signed copies: every try is a `document_workflow_signing_attempts` row; the health check alerts on an approved workflow with no copy and no failed try after 15 minutes, and `signing:check --retry` re-runs them.
- [x] Make `GenerateSignedDocument` idempotent (no-op if output exists). `signing::sign` returns early once the workflow has a signed copy and checks again under the workflow's row lock before saving, so concurrent attempts keep one copy and notify once (`tests/signing.rs`); a losing or failed attempt removes the file it uploaded.
- [ ] Redis processing key: set at acceptance, cleared in job middleware, TTL as safety net.
- [x] Explicit failure marker and "failed, retry" UI state. For signed copies: once nothing will try again, a `workflow.signed_document_failed` audit entry, an ops alert, and "Not made" with **Retry** on the approvals page.
- [ ] Expose processing state in page props and list queries.
- [ ] Websocket events for pending, finished, and failed, sent to the workflow channel after commit and after clearing Redis.
- [ ] Event versioning/ordering and client-side stale-event rejection.
- [ ] Private, tenant-scoped channel authorization.
- [ ] Client pending-entry store (`sessionStorage`) with expiry-triggers-refetch behaviour.
- [ ] Refetch on socket reconnect.
- [ ] Client-generated action ID echoed in events (and optionally used as the idempotency key).
- [ ] Friendly "already applied" handling for replayed actions.
- [ ] Tests: sync failure leaves no state or audit row, retry only on transient errors, duplicate dispatch, lost-event recovery by refetch, cross-tenant channel and key isolation.
