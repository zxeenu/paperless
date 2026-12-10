# What's Built

A reference for how each finished feature works: its routes, permissions, models and the rules it keeps. Open work is in [`TODO.md`](../TODO.md); the workflow design is in [`workflow-design.md`](workflow-design.md).

## Contents

- [Foundation](#foundation)
- [Tenancy and deployment](#tenancy-and-deployment)
- [Access control](#access-control)
- [Impersonation](#impersonation)
- [Users and accounts](#users-and-accounts)
- [Organization administration](#organization-administration)
- [Platform administration](#platform-administration)
- [Documents and uploads](#documents-and-uploads)
- [Folders and groups](#folders-and-groups)
- [Workflows](#workflows)
- [Signing](#signing)
- [Notifications](#notifications)
- [Settings and feature flags](#settings-and-feature-flags)
- [Operations](#operations)

## Foundation

- **Routes:** decorators with compile-time registration and OpenAPI generation (`crates/route-macros`), and generated TypeScript API types (`npm run types:api`).
- **Tenant ownership:** `#[tenant_owned]` and the `EnsureTenantOwnership` route middleware, applied to `DocumentWorkflow` and its child models.
- **Distributed locks:** `Lockable` and the `LockModel` route middleware: `409` on contention, released even if the request is cancelled.
- **Optimistic concurrency:** `#[versioned]` generates `versioned_update()` (an atomic compare-and-swap) and an `updating()` hook.
    - `versioned_update()` is the only write path for versioned models: the generated `updating()` hook rejects `update!`, and a `BEFORE UPDATE` trigger on `documents` and `document_workflows` rejects any update (bulk or raw SQL) that doesn't increment `version` by one.
    - A `versioned_update()` that changes nothing is a `409`, never silently dropped.
    - `EnsureVersion` route middleware compares the bound model's version with the request's `version` (`422` if missing, `409` if stale); used by `PATCH /documents/{document}`. `version` is in page props where records are edited (`DocumentListItem`).
    - `DocumentWorkflow` is versioned: every workflow write (edit draft, start, level activation, approve, reject) bumps `version`, and editing a draft returns `409` if the workflow changed since it was loaded.
- **Row locks:** everything that changes a running or starting workflow locks its row first (decide, start, placing boxes, the signed copy), on top of the `LockModel` request lock; draft edits are guarded by the workflow's version.
- **Conditional state changes:** every status change on a participant, level or recall only applies to a row still in the status it expects (`pending` for a participant deciding, a level being activated and a recall being decided or withdrawn; `active` for a level being completed), and a change that matches no row is a `409` that rolls back the whole decision. So code that forgets the row lock fails instead of advancing a workflow twice. Writers: `workflows/approval`, `workflows/start_action.rs`, `workflow_recalls`. Tested in `tests/workflow_decisions.rs` (`a_decision_on_a_level_that_isnt_active_changes_nothing`).
- **Race tests:** `#[laravel::test]` runs each test in one uncommitted transaction on one connection, so concurrent calls there run one after another and pass with or without locks. They live in `laravel dev:workflow-races` instead, which commits each call on its own connection against the local database and cleans up after. It covers simultaneous decisions (the last two approvals of a level, the same approval twice, an approval and a rejection), duplicate starts, two new workflows for one document, discarding a draft while it starts, a recall and an approval, and two recalls; removing the row locks or the unique index makes it fail.
- **Migrations:** each table is created whole by one migration, with its columns, indexes, constraints and triggers; nothing alters an earlier migration while the app isn't live. `require_version_increments` (`src/models/versioned.rs`) adds the version trigger for a versioned table, called by its create migration. `tenants.logo_document_id` is added in the `documents` migration, since `tenants` is created first.
- **Theme:** light and dark, following the operating system with a manual toggle.

## Tenancy and deployment

- **Organizations by domain:** the app answers only the platform domain, its subdomains and `TRUSTED_EXTERNAL_DOMAINS` (`trust_hosts` in `src/app.rs`), and an organization is found by its stored domain (`Tenant::for_host`), never by a header naming it. Membership is enforced, and platform-admin routes have their own group.
- **Proxies:** forwarded headers are trusted only from `TRUSTED_PROXIES` (Traefik's Docker network, `172.30.0.0/24`, in production), and the production app container publishes no ports, so it's reachable only through Traefik.
- **`tenant_id` on rows:** every document and workflow table carries it (see "Schema as built" in the design), with composite foreign keys so a child can never disagree with its parent's tenant. `users`, `tenant_users`, cache and job tables stay global.
- **Second lock in code:** `TenantOwned::ensure_belongs_to(tenant_id)` refuses a record of another organization, and `Document::ensure_stored_in_its_folder()` refuses a document whose file isn't under `documents/<its organization>/`. Code that follows ids from record to record outside a request's scoping calls them on everything it loads; so far that's the signed copy (see Signing). Mismatches fail loudly rather than being filtered out, so nothing is quietly dropped.
- **Isolation tests:** cross-tenant access for document and workflow routes, downloads, recalls, roles, grants, users, lists, notification reads and the documents broadcast channel (`tests/tenant_isolation.rs`). Storage keys, queued jobs and the upload webhook need no cross-tenant tests: keys are generated server-side (`documents/<organization id>/…`), uploads use a presigned URL for that key only, the webhook is API-key protected and takes the tenant from the stored document, and jobs read the tenant from database rows.
- **Production on one server:** `Dockerfile`, `infra/production/` (Compose with Traefik and a Cloudflare wildcard certificate, app, queue, Reverb, Postgres, RustFS), `deploy.sh`, `platform:admin`, trusted hosts for the internal webhook name. CI publishes the images.
- **Production email:** the `mail:test` command; `setup` warns about local mailers in production; the README covers Resend and SES.

## Access control

- **Roles and permissions:** `permissions` (mirrors the `PermissionName` enum, kept in step by the `permissions` seeder), tenant-scoped `roles`, `role_permissions`, `user_roles` (`RoleAssignment`) and `user_permissions`. Role assignments and direct grants can expire; roles, grants and assignments can be deactivated (tenant admins) or deleted (platform admins). `User::has_permission(tenant_id, name)` checks direct grants and roles. The `permissions` seeder assigns every tenant's Admin role to every platform admin.
- **Who sees what:** the Workflows list shows only workflows the user started or is a signatory in; the Documents list shows only the user's own uploads. Direct routes follow the same rules: the approvals page for the workflow's creator and signatories; document download for its uploader and its workflows' creators and signatories; renaming and creating a workflow for the uploader; loading, editing, placing and starting a draft for its creator. The checks are `Document::is_uploaded_by` / `involves` and `DocumentWorkflow::is_started_by` / `involves`, widened by these policies:
    - `DocumentPolicy::start_workflow`: the uploader, or anyone with `workflows.start` in the document's tenant, may create a workflow on a document (`POST /documents/{document}/workflows`).
    - `DocumentPolicy::download`: people involved with the document (uploader, workflow creators, signatories), anyone it's shared with through a folder, or anyone with `documents.download_any` in its tenant, may get a download link.
    - `UserPolicy` (permission-only, in the current tenant): `view_any` (`users.view`) guards `GET /users`; `impersonate` (`users.impersonate`) guards `POST /users/{user}/impersonation`. The sidebar's Users item and the Impersonate buttons follow the shared `can_view_users` and page `can_impersonate` flags.
- **`can` flags on list items:** computed from the same policies the actions are authorized by: workflows (`update` from `DocumentWorkflowPolicy::update`, `download` from `DocumentPolicy::download`) on the Workflows, organization Workflows and Dashboard lists; documents (`download`) on the organization Documents list; members (`update` from `UserPolicy::update_member`) on the Users page, besides its `impersonation_refusal`. State rules answered with `409` (already started, protected role, removing yourself) stay as facts on the item.
- **Roles page** (`/roles`, `roles.manage`): create, rename, change permissions, deactivate or reactivate; platform admins delete. Removed permissions are deactivated, not deleted. Roles can be duplicated (`POST /roles/{role}/copies`) as "Copy of …", keeping only permissions still allowed.
- **User access page** (`/users/{user}/access`, `users.manage_access`): assign roles and grant permissions directly with an optional expiry, change the expiry, deactivate or reactivate; platform admins delete. Shows what the user can do right now.
- **Tenant permissions** (`tenant_permissions`, soft-deleted): platform admins choose which permissions each organization may use, on `/platform/tenants`, and can copy another organization's set. A permission the organization isn't allowed stops working there, even through existing roles and grants, and the Roles and Access pages only offer allowed ones. The `permissions` seeder allows everything to organizations never configured. Platform admins hold every permission in every organization, whatever it is allowed.
- **Protected roles** (`roles.protected`; every organization's Admin role, backfilled): can't be renamed, changed, deactivated or deleted (`409`), and always keep a holder: deactivating, deleting or setting an expiry on the last active holder's assignment, or removing that holder from the organization (on the tenant or the platform), is refused. Platform admins don't count as holders. Copies of a protected role are ordinary roles.
    - Platform admins protect any active role, or lift a role's protection, from the organization's Roles page (`POST`/`DELETE /roles/{role}/protection`) or from the Roles drawer on `/platform/tenants` (`POST`/`DELETE /platform/roles/{role}/protection`).
    - The Admin role grants exactly the permissions the organization is allowed, and is re-synced whenever they change (editing, copying, creating the organization, the `permissions` seeder).

## Impersonation

- **Users page** (`/users`): the organization's members, searchable, with impersonation (`POST /users/{user}/impersonation`, `DELETE /impersonation`) and a banner to switch back.
- **Authorization:** besides `users.impersonate`, impersonating must never gain the impersonator anything (`UserPolicy::impersonate_member`, `User::impersonation_refusal`). Only platform admins can impersonate platform admins, and nobody can impersonate someone holding a permission they don't hold. The Users page greys out the Impersonate button with the reason.
- **`forbid_impersonation`** route middleware is the only place impersonation rules are enforced (no client checks): on starting an impersonation, signature upload, and workflow decisions. It allows them when `APP_ENV=local`, so they can be tested by impersonating.
- **Logs:** every request made while impersonating is recorded in `impersonation_logs` (`log_impersonation` middleware on the Web and Platform groups). `document_workflow_audit_logs.impersonator_id` is filled from the request context by the model's `creating` hook and shown in the approvals history.
- **Log pages,** filterable by person and path: `/organization/impersonation-logs` for the organization's own (needs `impersonation_logs.view`), and `/platform/impersonation-logs` for platform admins, across every organization and filterable by it.

## Users and accounts

- **Log out** (`POST /logout`) from the user menu in the header.
- **Forgot password** (`/forgot-password`): sends a link only to someone who may sign in at that domain (a member there, or a platform admin on the platform domain), and the link only works at such a domain. The same answer either way, rate limited per IP. Admins are told why instead of getting a link that wouldn't work (disabled account, or no organization).
- **Settings:** people change their own name (`PATCH /settings/profile`) and password (`PUT /settings/password`, with their current one; other sessions are signed out). Their own email can't be changed there; admins still can on the Users pages.
- **Login page** shows whose application it is: the organization at the hostname, with its name and logo.

## Organization administration

- **Members** (`users.manage`): add people (new accounts get a set-your-password email; existing accounts just join), edit name and email and send password resets for accounts that belong to this organization alone, and remove members, which deactivates their roles and grants there.
- **Organization documents** (`/organization/documents`, `documents.view_any`, `DocumentPolicy::view_any`): every document in the organization with its owner (name and email), filterable by owner and filename. Downloads follow `documents.download_any`, or the viewer's own uploads.
- **Organization workflows** (`/organization/workflows`, `workflows.view_any`, `DocumentWorkflowPolicy::view_any`): every workflow with its owner first, filterable by status, owner and search; read-only (no draft actions). `workflows.view_any` also opens any workflow's approvals page (`DocumentWorkflowPolicy::view`). Both pages sit in the sidebar's Organization group with the Organization overview.
- **Organization page** (`/organization`, `organization.manage`, `TenantPolicy::manage`): the organization's details, figures (members, documents, workflows in progress and approved, active roles), allowed permissions, and its logo.
- **Logo:** uploaded or removed on the Organization page (`POST`/`DELETE /organization/logo`) or by platform admins from the Organizations page (`/platform/tenants/{tenant}/logo`): an `image` of 1 MB or less, no SVG, stored as a `logo` document linked by `tenants.logo_document_id` (a composite FK, so it must be the organization's own document); a replaced or removed logo's document is soft-deleted. `GET /organization/logo` serves it publicly for the login page and header.
- **Recall approval** (`PUT /organization/recall-policy`): see Recalls under Workflows.

## Platform administration

- **All users** (`/platform/users`, on `PLATFORM_DOMAIN`, platform admins only): every user across tenants, filterable by organization; edit name, email and platform admin; disable sign-in (ends sessions, blocks login); send a password reset link that opens on the user's first organization's domain; add to or remove from organizations; manage roles and direct permissions in each organization. Platform admins on a tenant domain get a "Platform admin" sidebar link.
- **Impersonating across organizations:** in any of the user's organizations through a single-use, one-minute handoff link; stopping signs the admin out there and returns them to the platform.
- **Removing someone** from an organization (`DELETE /platform/memberships/{id}`) deactivates their roles and grants there, like the organization's Remove does (`TenantUser::remove`).
- **Organizations** (`/platform/tenants`): search by name, slug or domain; create (with its allowed permissions, all ticked by default, and its Admin role); rename or move to another domain; delete only when it has no members, documents or signatures, which also deletes its roles, grants and allowances and detaches its impersonation logs.
- **First admin:** creating an organization can also name its first admin (optional): a new account (name needed) is emailed a set-password link on the organization's domain; an existing account just joins. Either way they become a member holding the Admin role.

## Documents and uploads

- **Upload** via presigned URLs, the RustFS webhook, and a `DocumentUploaded` broadcast. The tenant-scoped document list shows per-status workflow counts.
    - **Throttled:** handing out presigned upload URLs is limited per user, each route with its own counter: `POST /documents/upload/start` (which answers `201 Created`, having made the document's record) to 20 a minute and 200 an hour (`document-uploads`), `POST /signatures/upload/start` to 5 a minute and 20 an hour (`signature-uploads`). Past it, `429` with `Retry-After`. Tested in `tests/document_upload_checks.rs` and `tests/signature_upload.rs`.
- **PDF validation:**
    - The limit is the platform setting `max_pdf_upload_mb` (default 25, 1–1024), sent to the upload form.
    - Starting an upload refuses (`422`) anything but a `.pdf` of `application/pdf`, empty files, and files over the limit, by their declared size. The browser checks the same first.
    - Storage can't enforce the declared size, so the webhook measures the real file, then opens it with lopdf: it must have the `%PDF-` header, parse, open without a password and have a page. Otherwise the document is soft-deleted, the file is deleted from storage, the uploader gets an "Upload refused" message saying why, and `DocumentRefused` refreshes document lists.
- **Stalled uploads** (`CheckStaleUploads`, every five minutes on the scheduler): uploads still unfinished five minutes after they started are looked for in storage. A file that's there is checked and completed as the webhook would have (`uploads::finish`, shared with the webhook); a missing one counts an attempt (`documents.upload_check_attempts`), and after 3 the document is soft-deleted and the uploader gets an "Upload failed" notification (`NotificationType::UploadFailed`, in-app and email). Runs as the `scheduler` service in production and `dev:schedule` locally.
- **Storage** keeps each organization's files under `documents/<organization id>/`; `storage:organize` (with `--dry-run`) moved older files there.
- **Properties** (`GET /documents/{document}/properties`, for anyone who may download it): details, workflow counts by status with each workflow (linked when the viewer may open it), and the folders it's in that the viewer can see. A drawer from the Documents page's "Properties" action.

## Folders and groups

- **Folders** (`/folders`, `/folders/{folder}`): anyone makes private folders (soft-deleted). A document can be in many folders (`folder_documents`, soft-deleted when taken out; filing again adds a new row). Everyone who can see a folder sees its documents and can download them (`DocumentPolicy::download` checks `Folder::shares_document_with`).
- **Owner only:** renames, deletes, files documents (their own uploads, or any with `documents.view_any`) and shares it (`PUT /folders/{folder}/sharing`): with other members (no permission needed), with the whole organization (`folders.share_organization`), or with the groups an admin allowed them. Losing a permission or grant keeps existing shares; taking them off needs nothing.
- **Filing from Documents:** "Add to folder" (`POST /documents/{document}/folders`) files a document in any of the user's own folders; taking it out is done from the folder.
- **User groups** (`/groups`, `groups.manage`, soft-deleted): a name, members (`group_members`), and the people allowed to share with the group (`group_share_grants`; those who manage groups may share with any). Deleted groups grant nothing. Leaving an organization removes the person from its groups, their grants, and folders shared with them personally.

## Workflows

- **Schema:** migrations for the workflow tables, `user_signature_documents` and `document_workflow_audit_logs`, with models, relationships and factories for each, and typed enums for workflow, level, participant, recall and field statuses and types (`#[derive(Enum)]`, next to each model).
    - One ongoing-or-approved workflow per document: `document_workflows_one_ongoing_per_document` covers draft, pending, recall-pending and approved workflows that aren't discarded; creating answers `409` if it trips. This also enforces "no new workflow after `approved`", while a rejected or recalled document can have a new one; the Documents page greys out "Configure signature workflow" with the reason (`tests/workflows.rs`).
    - Unique `(document_workflow_id, level)` among levels that aren't removed (`document_workflow_levels_unique_level`).
    - At most one active level per workflow (`document_workflow_levels_one_active`, among levels that aren't removed).
    - `CHECK` constraints: `max_level > 0`; `current_level` and `previous_current_level` empty or between 1 and `max_level`; `level > 0`; a field's `page > 0` and its `x`, `y`, `width` and `height` between 0 and 1 (whether a box fits on the page is the app's check, which allows for rounding). Tested in `tests/document_workflow_models.rs`.
- **State machine:** `WorkflowAction` and `WorkflowStatus::allowed_actions`, the one table of what each status allows, keyed on the `status` column (the audit log is the history, not the state). Targets aren't in the table, since some depend on the outcome (an approval may finish the level, the workflow, or neither). The table says what the status allows; policies say who may. Handlers call `workflow.ensure_allows(action)` (`409` with a message from the table) beside `authorize`, and the `can` flags combine both, so the UI never checks the status itself. Start and decide re-check the table on the row they lock.
- **Builder:** a `draft` workflow with levels, participants and fields (`POST /documents/{document}/workflows`, `PUT /workflows/{document_workflow}/fields`). Edit a draft's name, levels and signatories from the documents list (`GET`/`PUT /workflows/{document_workflow}`); signatories who stay keep their placed boxes.
- **Signature placement** (`/workflows/{document_workflow}/signature-placement`): PDF rendering, field placement and a signatory picker, on the real workflow and document.
- **Discard a draft** (`DELETE /workflows/{document_workflow}`, for its creator, from the documents and workflows lists): the draft is soft-deleted with a `workflow.discarded` audit entry, its pages answer `404`, and the document is free for a new workflow.
- **Start** (`POST /workflows/{document_workflow}/start`): under a row lock, re-checks the draft is ready, moves it `draft` → `pending`, activates level 1, snapshots `original_document_sha256`, writes a `workflow.started` audit row, and notifies level 1's signatories (`signature_requested`) and the owner over Reverb after commit. Start buttons on the documents list and placement page.
- **Decisions:** approve or reject, progressing levels; a rejection marks every later level `skipped`, and the level where it stopped stays current.
- **Review and sign:** `GET /workflows/{document_workflow}/review` (the PDF with the signatory's boxes and their saved signature) and `POST /workflows/{document_workflow}/decision` (approve or reject with a reason). The generic flow in `workflows/approval/` records the decision, completes the level once everyone in it approved, activates the next level or approves the workflow, and notifies; each workflow type supplies its own review data and approval step (`approval/electronic_signature.rs` records the saved signature and its hash on the participant).
- **Recalls:** the creator recalls from the approvals page with a reason (`POST /workflows/{id}/recalls`). The organization's recall approval (Organization page, `PUT /organization/recall-policy`) covers nobody, everyone, or selected members; when it covers the requester the workflow waits in `recall_pending` with decisions paused until someone holding `workflows.decide_recalls` approves or refuses (`PUT /workflow-recalls/{id}`, not their own request), or the requester withdraws (`DELETE /workflow-recalls/{id}`). Recalling skips levels that never started and keeps earlier decisions. The workflow's `recall_policy` records which way it went.
- **Audit log:** entries for created, started, discarded, participant approved and rejected, level activated, approved, recall requested, decided and withdrawn, recalled, and the signed copy made or failed. Each keeps the actor's and impersonator's name and email and the organization's name and domain as they were (`actor_name`, `actor_email`, `impersonator_*`, `tenant_name`, `tenant_domain`), filled in by its creating hook; participants keep `decided_name` and `decided_email` from their decision. The approvals page and the signed PDF's audit trail read these, so a later rename or email change doesn't rewrite history.
- **Workflows list** (`/workflows`): status tabs with counts, search by workflow or document, type, progress, and draft actions.
- **Approvals page** (`/workflows/{document_workflow}/approvals`): each level as a timeline with its approvers' decisions, dates and rejection reasons, an overall progress summary, and the audit-log history. Linked from the workflows list.
- **Properties** (`GET /workflows/{document_workflow}/properties`, for anyone who may open its approvals): document, creator and dates, whether the signed copy exists, counts of signatories, boxes, comments and recall requests, and the levels as the approvals timeline. A drawer from the Workflows page's "Properties" action.
- **Dashboard** (`/`): counts for waiting signatures, the user's workflows in progress, drafts and approvals this month; the oldest waiting requests, the user's running workflows with their progress, recent activity on workflows they started or sign in (with impersonators shown), their recent uploads, and a prompt to save a signature.

## Signing

- **Signatures page** (`/signatures`): waiting, upcoming and completed requests for the signed-in user, with their boxes and levels.
- **Upload a PNG signature:** `POST /signatures/upload/start` hands out a presigned PUT, the RustFS webhook dispatches `SignatureUploaded`, and a queued listener checks it's a PNG of 1 MB or less before linking it in `user_signature_documents` (replacing soft-deletes the previous link). A bad file is deleted and the uploader gets an error notification; `SignatureProcessed` tells the page either way.
- **Draw a signature:** the Draw button opens a pad (mouse, finger or pen, with undo and clear). The drawing is cropped, enlarged and saved as a transparent PNG through the same upload and checks as an uploaded one.
- **The signed copy:** when a workflow is approved, `WorkflowApproved` is dispatched after the commit and the queued `make_signed_copy` listener runs `signing::sign`.
    - It checks the original against its recorded SHA-256 and each signatory's image against the hash recorded when they approved, then stamps the image into their signature and initials boxes and the day they signed into date boxes (`signing::stamp`, honouring each page's crop box and `/Rotate`, the page's own content kept intact).
    - The copy is a new `signed` document with its SHA-256, linked as the workflow's `signed_document_id`/`signed_document_sha256`, with a `workflow.signed_document_created` audit entry. The original is never changed.
    - After the signed pages come audit-trail pages (`signing::audit_trail`): the workflow, the original with its SHA-256, each level's signatories with their decision and signature hash, and every audit-log event oldest first, with impersonators, levels and rejection reasons; footers number the trail's pages, and the copy's SHA-256 covers them.
    - The workflows lists put "Download signed PDF" first once it exists. The approvals page shows it with its hash and a download (`GET /workflows/{document_workflow}/signed-document/download-link`, for whoever may download the original).
- **Organization checks:** everything the copy is made from (the original, each signatory's participation, saved signature and its image, the boxes, levels and audit entries) must be the workflow's organization's, and each file must be in that organization's storage folder. Otherwise no copy is made, and the failure is kept and alerted like any other (`tests/signing.rs`, `tests/tenant_isolation.rs`).
- **Organization line:** the trail's Workflow section names the organization and its domain as the audit log recorded them, from the latest entry, so renaming the organization later doesn't change a copy made again.
- **Made once:** `signing::sign` returns early once the workflow has a signed copy and checks again under the workflow's row lock before saving, so concurrent attempts keep one copy and notify once (`tests/signing.rs`); a losing or failed attempt removes the file it uploaded.
- **Attempts and failures:** every try is a `document_workflow_signing_attempts` row. Once nothing will try again: a `workflow.signed_document_failed` audit entry, an ops alert, and "Not made" with **Retry** on the approvals page. The health check alerts on an approved workflow with no copy and no failed try after 15 minutes, and `signing:check --retry` re-runs them.
- **Retry** (`POST /workflows/{id}/signed-document`): for the workflow's creator or anyone with `electronic_signatures.retry`. It runs `signing::sign` right away and flashes the outcome; `409` if the workflow isn't approved or the copy already exists.

## Notifications

- **Types** in code (`NotificationType`): `signature_requested` (a workflow starts or reaches your level), `workflow_approved`, `workflow_rejected`, `signed_copy_ready`, `upload_failed`; for recalls, `recall_requested` (to deciders), `recall_decided` (to the requester) and `workflow_recalled` (to every signatory).
- **Channels:** `in_app`, `email` and `telegram`, each with sensible defaults per notification.
- **Three levels of settings,** per type and channel: the platform (`platform_notification_settings`, `/platform/notifications`) sets on or off and whether organizations may change it; the organization (`tenant_notification_settings`, `/organization/notifications`, `notifications.manage`) the same for its members, in four states; a member (`user_notification_settings`, the Notifications tab in Settings) chooses where allowed. A missing row inherits; the first level that allows no changes decides; with nothing set everything is on and changeable. Choices below a level that stopped allowing changes are kept but ignored.
- **Sending:** `notifications::notify(tenant_id, user_ids, notification)` resolves each person's channels and records every delivery, sent or skipped and by whose setting, in `notification_deliveries`. In a transaction it all waits for the commit.
- **In-app:** sent deliveries are the inbox. The header bell shows the unread count (shared `unread_notifications`) and the latest few (`GET /notifications/recent`); `InboxNotificationArrived` on `users.{id}` bumps it live and shows a toast; `POST /notification-reads` marks one or all read; `/notifications` lists them all.
- **Email:** `NotificationEmail` (`mail/notification.html`), queued, linking to the organization's domain. Locally it goes to Mailpit (`MAIL_MAILER=mailpit`, `http://localhost:8025`).
- **Telegram:** members connect under Settings → Telegram (username, Start on the bot through a link carrying a one-time token, 6-digit code from the bot), stored in `telegram_accounts` with the Telegram user id, chat id and username. Starts are found by reading `getUpdates` without consuming it, so servers sharing the bot and `telegram:setup` all still see them. Telegram is a channel only while the platform's `telegram` flag is on, the organization's `telegram_notifications` is on and the member connected; messages are queued (`SendTelegramNotification`) and name the organization under the usual header.
- **What was sent:** the organization's and the platform's Notifications pages list what was sent or skipped, filtered by person, channel and type (a user's page links there); members' inbox switches between in-app, emailed and both.

## Settings and feature flags

- **Dynamic configs:** arbitrary settings for the platform and each organization. Keys are declared in code (`ConfigKey`, `PlatformConfigKey`) with a type (text, on/off, number or JSON object) and a default; values are checked against the type when saved. Organizations edit theirs on `/organization` (`organization.manage`), platform admins edit the platform's on `/platform/settings`. Stored in `dynamic_tenant_configs` and `dynamic_platform_configs`.
- **`laravel settings:defaults`** stores the built-in defaults as rows: platform notification settings and platform config keys, plus each organization's config keys with `--tenants`. It fills in only what's missing unless `--force`. It never writes organization or member notification rows, since those would block later platform changes.
- **Feature flags** in the database, switched with `feature:enable` / `feature:disable` / `feature:list` or the Features page.
    - Platform-only flags: `telegram` (the whole integration; off sends nothing, on opts no organization in) and `ops_telegram` (the ops group only).
    - Per organization: `Tenant` is a feature scope (`ScopeKey("Tenant", id)`), switched with `--tenant <slug>`. The first is `telegram_notifications`; each organization opts in on its own, the platform's included, with no platform switch above it. The Organizations page has a **Features** row action with a drawer of that organization's switches.
    - **Features page** (`/platform/features`): switches for app-wide flags and, per organization, a table of organizations; each shows who last switched it and when, with the 20 latest changes below. Every switch (page or console) is recorded in `feature_changes` through `features::switch`.

## Operations

- **Telegram ops group:** a daily heartbeat (`SendHeartbeat`, hourly with `ops::is_heartbeat_hour` picking `OPS_HEARTBEAT_HOUR` in `OPS_TIMEZONE`) and alerts (`ops::check_health` in the scheduler every five minutes: failed jobs, a stuck queue, signed copies that never arrived; once an hour per problem), each in its own topic and headed with the app and environment. `ops:test` sends both now; `telegram:setup` walks through setting up the group.
- **Storage audit** (`storage:audit`, daily; `--alert` tells the ops group): every file under `documents/` belongs to a document, and every uploaded document's file is there. Changes nothing.
- **Signing check** (`signing:check`, with `--retry`): approved workflows still missing their signed copy.
- **No wiping production:** `migrate:fresh` is refused when `APP_ENV` is `production`, even with `--force` (`REFUSED_IN_PRODUCTION` in `src/console/mod.rs`, checked in `main` before any command runs). The framework itself only asks for confirmation.
- **Changelogs:** `CHANGELOG.md` records every change for developers and operators; `resources/changelog/whats-new.md` records only what people using the app will notice, for the planned "What's new" page. Both follow Keep a Changelog, with an `Unreleased` section until a release.
- **Setup:** `setup:fresh:dev` builds a local database with organizations, admins (from declared variables), demo users, defaults and flags; `setup:fresh:prod` does the production equivalent.
