# Changelog

Every change to Paperless, for developers and operators. What people using the app will notice is in [`resources/changelog/whats-new.md`](resources/changelog/whats-new.md), shown on its "What's new" page.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [semantic versioning](https://semver.org/). Changes before this file are in the git history.

## [Unreleased]

### Added

- The signed PDF's audit trail names the organization and its domain, as the audit log recorded them, so renaming the organization later doesn't change a copy made again.
- Organization checks when making a signed copy: `TenantOwned::ensure_belongs_to` refuses a record of another organization, and `Document::ensure_stored_in_its_folder` refuses a file outside its organization's storage folder. A mismatch stops the copy and is kept and alerted as a failed attempt.
- `migrate:fresh` is refused when `APP_ENV` is `production`, even with `--force`.
- Tests that an approved document refuses a new workflow (in the handler and the database) and that a rejected or recalled one allows it.

### Changed

- The roadmap is split: `TODO.md` holds open work only; built features are described in `docs/features.md`, the workflow design in `docs/workflow-design.md`, and async workflow actions in `docs/workflow-actions.md` (formerly `WORKFLOW_JOBS.md`).
- `Document::factory().for_tenant(..)` gives documents a storage key in their organization's folder, like real uploads.
