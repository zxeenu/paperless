---
name: updating-roadmap
description: Keeps TODO.md and docs/ in step when work lands — moves a finished roadmap item out of TODO.md and describes the feature in docs/features.md, updates partly done items, and adds newly found work. Use whenever a change finishes, partly finishes, or makes obsolete an item in TODO.md, or when adding, closing or reorganizing roadmap items.
---

# Updating the Roadmap

`TODO.md` lists open work only. Finished work is described in `docs/features.md`, never left ticked in the roadmap. The workflow design lives in `docs/workflow-design.md` ("design §N" in the roadmap) and the async-actions plan in `docs/workflow-actions.md`.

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

- Work the change revealed but didn't do: add it to `TODO.md` under the right section, as a short imperative item that says what's missing and, where useful, which file or design section it concerns.
- An item that no longer applies: delete it, and if the reason is a decision rather than a feature, record it under "Decisions" in `docs/workflow-design.md`.
- Don't duplicate: merge an item into an existing one that covers the same work.

## 5. Style

- Match the existing files: `-` bullets, 4-space nesting, backticks for routes, permissions, types, files and commands. Neither file is run through Prettier.
- Keep `TODO.md` short: one or two lines per item, details in sub-items. The detail belongs in the docs once the work is done.
- Use the names the code uses (handler paths, `PermissionName` values, audit action strings), and verify them with a search before writing them down.
