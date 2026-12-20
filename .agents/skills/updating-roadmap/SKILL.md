---

name: updating-roadmap
description: Keeps TODO.md, docs/ and the changelogs in step when work lands — moves a finished roadmap item out of TODO.md and describes the feature in docs/features.md, records every finished change in CHANGELOG.md (and in resources/changelog/whats-new.md when people using the app will notice it), updates partly done items, and adds newly found work. Use whenever a change is finished (on the roadmap or not), partly finishes or makes obsolete an item in TODO.md, or when adding, closing or reorganizing roadmap items.
---

# Updating the Roadmap

`TODO.md` lists near-term open work only. The security and compliance backlog and ideas for someday are in `docs/backlog.md`; an item moves into `TODO.md` when it's next, and a finished backlog item is deleted from there the same way. Finished work is described in `docs/features.md`, never left ticked in the roadmap. The workflow design lives in `docs/workflow-design.md` ("design §N" in the roadmap) and the async-actions plan in `docs/workflow-actions.md`.

Every finished change is also recorded in two changelogs, each for its own readers:

- `CHANGELOG.md` (repository root): every change, for developers and operators.
- `resources/changelog/whats-new.md`: only what people using the app will notice, written for the app's "What's new" page (not built yet; see `TODO.md`).

Do this as part of the change that finishes the work, not as a separate pass.

## 1. Check what the change touches

Before finishing a task, read `TODO.md` and find every item the change affects: the one you were asked to do, and any others it happened to finish, shrink or make obsolete. Check the claim against the code; don't mark something done because it sounds done.

## 2. A finished item

1. **Describe it in `docs/features.md`,** under the area it belongs to (see that file's contents list; add a new `##` area and a contents entry only if none fits). Write it like its neighbours: a bold lead-in, then what it does and how — routes with their HTTP method, the permission and policy that guard it, models and tables, status codes for refusals, jobs or commands, and the tests that cover it. Describe behaviour as it is, in the present tense, not as a changelog ("Cancelling a workflow (`POST …`) …", not "Added cancelling").
2. **Fold it into an existing entry** when it extends one (a new notification type goes in the Notifications **Types** list, a new audit action in Workflows' **Audit log** list), rather than adding a separate bullet.
3. **Delete it from `TODO.md`.** Remove the whole item with its sub-items. If its parent now has no open sub-items, finish the parent too. Drop a section heading left empty (except "Next up": promote the next most important open item into it).
4. **Update the design docs** if the implementation differs from `docs/workflow-design.md` or `docs/workflow-actions.md`: say what was built and where, briefly, in the relevant section (as "Schema as built" and §16 do). Record a settled question under "Decisions" in the workflow design.

## 3. A partly finished item

Describe the finished part in `docs/features.md` as above, and rewrite the `TODO.md` item so it names only what's left. Don't leave ticked sub-items in the roadmap.

## 4. New or obsolete work

- Work the change revealed but didn't do: add it to `TODO.md` under the right section (or to `docs/backlog.md` if it isn't near-term), as a short imperative item that says what's missing and, where useful, which file or design section it concerns.
- An item that no longer applies: delete it, and if the reason is a decision rather than a feature, record it under "Decisions" in `docs/workflow-design.md`.
- Don't duplicate: merge an item into an existing one that covers the same work.

## 5. The changelogs

Do this for every finished change, whether or not it was on the roadmap: a feature, a fix, a new command, a migration.

1. **`CHANGELOG.md`:** add a line under `## [Unreleased]`, in the group it belongs to (`### Added`, `### Changed`, `### Fixed`, `### Removed`; add the heading if it's missing). Be specific and technical: the command, setting, route or migration by name, and anything an operator must do ("Run `storage:organize` once after deploying"). One line per change; group a feature's parts into one line.
2. **`resources/changelog/whats-new.md`:** only if someone using the app (a member, an organization admin or a platform admin) will see or feel the difference. Add a line under `## Unreleased`, in plain words about what they can now do or what changed for them, with no code, file or command names: "Signed PDFs now name your organization in their audit trail", not "Added the Organization field to `signing::trail`". Internal work (tests, refactors, checks with no visible effect, operations) never goes here.
3. **Don't edit released sections.** A mistake in a released entry is corrected by a new entry.
4. **At a release** (not part of finishing work): `## [Unreleased]` becomes `## [x.y.z] - YYYY-MM-DD` in `CHANGELOG.md`, and `## Unreleased` becomes `## x.y.z - YYYY-MM-DD` in `whats-new.md`, each with a fresh empty `Unreleased` above. The version follows semantic versioning: patch for fixes, minor for features, major for changes people must act on; below `1.0.0` until going live.

## 6. Style

- Match the existing files: `-` bullets, 4-space nesting, backticks for routes, permissions, types, files and commands. None of these files is run through Prettier.
- Findings that aren't work (a test result, a measured behaviour) are plain bullets in `TODO.md`, not ticked checkboxes.
- Keep `TODO.md` short: one or two lines per item, details in sub-items. The detail belongs in the docs once the work is done.
- Use the names the code uses (handler paths, `PermissionName` values, audit action strings), and verify them with a search before writing them down.
