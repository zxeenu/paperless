# Changelog

Every change to Paperless, for developers and operators. What people using the app will notice is in [`resources/changelog/whats-new.md`](resources/changelog/whats-new.md), shown on its "What's new" page.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [semantic versioning](https://semver.org/). Changes before this file are in the git history.

## [Unreleased]

### Added

- Platform rules for every organization setting (`ConfigKey`), the same way notification settings work: a value for every organization (`platform_config_rules`, under Organization settings on `/platform/settings`) and for one organization (`tenant_config_rules`, a Settings drawer on `/platform/tenants`), each with "Organizations may change this". An open rule is a starting value; a locked one decides, and the organization's own `PUT`/`DELETE /organization/configs/{key}` answers `409`. An organization's choice under a lock is kept for when it's unlocked. The Organization page's `configs` are now `TenantConfigItem`s with `decided_by` and `organization_may_change` instead of `is_set`.
- A "Local tools" group in the sidebar for platform admins in local development (`APP_ENV=local` only): Mailpit while it's the mailer (`MAILPIT_URL`), and the RustFS console (new `RUSTFS_CONSOLE_URL`, default `http://127.0.0.1:9003/rustfs/console/`). Each shows only once the browser finds it answering, and opens in a new tab. Shared as `local_tools`, empty everywhere else.
- "Find where to sign in" (`GET`/`POST /find-organization`, platform domain only): someone enters their email and is sent one email (`SignInPagesEmail`) linking to the sign-in page of each organization they belong to. It signs nobody in. Same answer for every address; rate limited per IP and per address. Organizations can opt out with the new `login.hide_from_sign_in_emails` setting ("Leave out of sign-in emails"). This replaces the roadmap's plan of signing in on the platform domain and handing off to the organization.
- Throttling on the routes that hand out presigned upload URLs, per user: documents 20 a minute and 200 an hour, signatures and logos 5 a minute and 20 an hour; past it, `429`.
- Drag-and-drop uploads: PDFs dropped on the upload drawer, or anywhere on the documents page (which opens the drawer), collect in a list of up to five where each can be removed; "Upload N PDFs" sends them with a progress bar each, then the drawer closes slowly once all uploaded.
- Drop zones for the saved signature and the organization logo, one file at a time, through a shared `FileDropZone` component (also used by the upload drawer). The logo uploads as soon as it's dropped or chosen, without the separate Upload logo button.
- `LogoUploaded` and `LogoProcessed` events, and the queued `use_uploaded_logo` listener (`src/listeners/logos.rs`), which checks an uploaded logo's first bytes against its declared type and makes it the organization's logo, or deletes it and tells the uploader.
- The Overview's "Upload a document" opens the documents page with its upload drawer already open (`/documents#upload`).
- The signed PDF's audit trail names the organization and its domain, as the audit log recorded them, so renaming the organization later doesn't change a copy made again.
- Organization checks when making a signed copy: `TenantOwned::ensure_belongs_to` refuses a record of another organization, and `Document::ensure_stored_in_its_folder` refuses a file outside its organization's storage folder. A mismatch stops the copy and is kept and alerted as a failed attempt.
- `migrate:fresh` is refused when `APP_ENV` is `production`, even with `--force`.
- Tests that an approved document refuses a new workflow (in the handler and the database) and that a rejected or recalled one allows it.
- Database constraints on workflows: at most one active level per workflow (`document_workflow_levels_one_active`), and `CHECK`s on `max_level`, `current_level`, `previous_current_level`, `level`, a field's `page`, and its position and size.

### Changed

- The landing page and README lead with what Paperless is for: replacing enterprise e-sign tooling for internal PDF approvals, with organizational workflows, accountability and a self-hosted audit trail. Both add a "Who it's for" section listing what it fits and what it isn't built for yet (outside signers, certificate-based and advanced or qualified signatures, a public signing network), since internal approvals are the only flow supported. The landing page's title and description say the same.
- `settings:defaults` no longer has `--tenants`: a stored organization value would now hide the platform's starting value, as organization notification rows always would. `setup:fresh:dev` runs it without.
- Tests run on an in-memory SQLite database by default, instead of numbered copies of `storage/app/database.sqlite`. The framework let a test's copy go before its connection had closed, so the next test to take it sometimes failed to boot ("the SQLite database is locked by another connection's write"): 5 runs in 15 failed before, none in 15 after. The suite takes about 4 seconds instead of 2.3, since each test runs the migrations. `TEST_DATABASE_URL` still picks Postgres. The old copies (`storage/app/database_*.sqlite`) can be deleted.

- The upload webhook (`POST /api/webhooks/rustfs`) queues a `FinishUpload` job per arrived file and answers `202 Accepted`, instead of downloading and checking each file inside the request and answering `200`. The job retries a slow or failing storage read (4 tries, backing off to 5 minutes), alerts ops when it gives up, and leaves the upload to `CheckStaleUploads`. Needs a queue worker running, as signatures and logos already do.

- `POST /documents/upload/start` and `POST /signatures/upload/start` answer `201 Created`, since each creates a document record, instead of `200`. The route macro now reads `(StatusCode, Json<T>)` handlers, and puts a handler's JSON body only on its success statuses: error statuses listed in `responses(...)` used to be documented with the success body, and now show the error body.
- Logos upload straight to storage, like signatures, instead of through the app. `POST /organization/logo` and `POST /platform/tenants/{tenant}/logo` take JSON `{ content_type, size_bytes }` (PNG, JPEG, GIF, WebP or BMP, 1 MB or less) and answer `201 Created` with a presigned URL, instead of taking the file as a form and redirecting. The logo replaces the old one once storage's webhook (or `CheckStaleUploads`, which now covers logos) has it and it's been checked; the form waits for `LogoProcessed` on the uploader's channel, then reloads. `Tenant::replace_logo` gives way to `Tenant::start_logo` and `Tenant::use_logo`.
- HTTP errors are raised with `StatusCode` constants (`StatusCode::CONFLICT`) instead of numbers, across every handler, model and job; `AGENTS.md` and the `writing-handlers` skill make it the rule. Routes declare their statuses the same way, `responses(StatusCode::CREATED, StatusCode::FORBIDDEN)`: the route macro takes `StatusCode` constants and refuses numbers.

- Status changes on participants, levels and recalls only apply when the row is still in the status they expect, and answer `409` otherwise, rolling back the decision. A level that isn't active can no longer be completed by approving its last signature.

- Migrations are folded into the ones that create their tables: the ten migrations that altered or backfilled earlier tables are gone, and the backfill of names on workflow history with them. **Every existing database must be rebuilt:** locally `migrate:fresh` then `setup:fresh:dev`; on the test deployment (production, which refuses `migrate:fresh`) drop the database volume and run `setup:fresh:prod`.

- The roadmap is split: `TODO.md` holds open work only; built features are described in `docs/features.md`, the workflow design in `docs/workflow-design.md`, and async workflow actions in `docs/workflow-actions.md` (formerly `WORKFLOW_JOBS.md`).
- `Document::factory().for_tenant(..)` gives documents a storage key in their organization's folder, like real uploads.

### Fixed

- Text settings can be emptied, such as clearing the sign-in welcome message: `ConvertEmptyStringsToNull` now leaves the `value` field alone, so `""` is saved as empty text instead of arriving as `null` and being refused as "Must be text." This applies to organization settings, platform settings and the platform's rules.
