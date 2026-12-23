---

name: writing-handlers
description: This application's conventions for HTTP handlers under src/http/handlers/ — file naming with the `_page`, `_action` and `_query` suffixes, the route-macros attributes, route groups, tenant scoping, authorization, responses, and how a new handler reaches the frontend types and tests. Use when adding, renaming or changing any route or handler.
---

# Writing Handlers

Read `writing-laravel-rust-apps` for the framework itself. This skill is how _this_ app lays handlers out; match it exactly and check a sibling handler before writing a new one.

## 1. One handler per file, named by what it returns

Each route is one file holding one `pub async fn handler(...)`, under a module named for its resource (`src/http/handlers/<resource>/`). The file name is `<what>_<kind>.rs`, and the suffix says what the route returns:

| Suffix    | Verb                          | Returns                                                                                                                               | Examples                                                         |
| --------- | ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
| `_page`   | `GET`                         | `Page` from `inertia::render("Resource/Name", Props)`                                                                                 | `roles_page.rs`, `folder_page.rs`, `platform/users/show_page.rs` |
| `_action` | `POST`/`PATCH`/`PUT`/`DELETE` | `HttpResponse` from `inertia.flash(...).back()`, or `Redirect`; `Json<...Response>` only for actions the frontend calls through `api` | `store_action.rs`, `update_action.rs`, `destroy_action.rs`       |
| `_query`  | `GET`                         | `Json<T>` read by the frontend through `api.GET(...)` (react-query), never a page                                                     | `eligible_signatories_query.rs`, `properties_query.rs`           |

- Actions are named for the CRUD verb: `store_action`, `update_action`, `destroy_action`. A `GET` that serves a file (not a page or JSON) is a `show_action` (`organization_logo/show_action.rs`).
- Pages are named for what they show: `<resources>_page` for a list (`folders_page`), `<resource>_page` for one record (`folder_page`), or `index_page` / `show_page` inside platform modules.
- Queries are named for the data they answer with: `eligible_signatories_query`, `properties_query`, `show_query`.
- Code shared by a module's handlers lives in its `mod.rs` (request structs, validation helpers, option types such as `PermissionOption`), or in an unsuffixed helper module when it's larger (`users/access.rs`, `workflows/readiness.rs`). Logic used across modules or by models belongs on the model (`src/models/`).
- Register each new file in its `mod.rs` (`pub mod store_action;`, alphabetical) and each new module in `src/http/handlers/mod.rs`. Routes register themselves through the macro; nothing goes in `src/routes/`.

## 2. Resources, not verbs

Keep modules to CRUD. An operation that isn't CRUD on an existing resource becomes its own resource module, named for the thing created or changed, with CRUD-named handlers:

- Duplicating a role → `role_copies/store_action.rs` (`POST /roles/{role}/copies`)
- Protecting a role → `role_protections/{store,destroy}_action.rs` (`POST`/`DELETE /roles/{role}/protection`)
- A folder's sharing → `folder_sharing/update_action.rs` (`PUT /folders/{folder}/sharing`)
- Filing a document from either side → `folder_documents/` (`/folders/{folder}/documents`) and `document_folders/` (`/documents/{document}/folders`)

A few older routes use verbs (`POST /workflows/{document_workflow}/start`); don't add more.

## 3. The route macro

Routes are declared with `route_macros::{get, post, patch, put, delete}` on the handler:

```rust
#[patch(
    path = "/groups/{group}",
    group = Web,
    body = SaveGroupRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Group>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut group): Bound<Group>,
    request: ValidRequest<SaveGroupRequest>,
) -> laravel::Result<HttpResponse> {
```

- `path` — kebab-case segments; route parameters are the model's snake-case name (`{document_workflow}`, `{folder}`) so `Bound<Model>` finds them. Several `Bound<_>` arguments work in one route (`/folders/{folder}/documents/{document}`).
- `group` — `Web` (tenant domain: `identify_tenant`, `Authenticate`, `ensure_user_enabled`, `ensure_two_factor` (only holds people back where two-factor is required of them), `log_impersonation`, `ensure_tenant_membership`), `Platform` (registered on the platform domain only, so other hosts get a `404` from the router; platform admins only), or `Api`. See `src/routes/web.rs`.
- `props = T` on pages, `body = T` on actions with input, `query = T` with a `#[laravel::query]` struct. These feed the OpenAPI document, so every page's props and every body must derive `schemars::JsonSchema`.
- `responses(...)` — the statuses the route can answer with besides errors common to all routes, as `StatusCode` constants: `StatusCode::FOUND` for redirecting actions, `StatusCode::OK` for queries (`StatusCode::CREATED` when one creates a record), plus `FORBIDDEN`, `NOT_FOUND`, `CONFLICT`, `UNPROCESSABLE_ENTITY` and `TOO_MANY_REQUESTS` as they apply. The macro refuses a bare number, and the file needn't import `StatusCode` for it. The JSON body is documented on the success statuses only.
- `middleware(...)` adds route middleware; `without_middleware(...)` drops group middleware, as for public routes (`without_middleware(laravel::auth::Authenticate, ensure_tenant_membership)`).

## 4. The handler body

Read top-down: guards, authorization, work, response.

1. **Tenant scoping.** Every route that binds a tenant-owned model adds `middleware(EnsureTenantOwnership::<Model>::new())`, which answers `404` for another tenant's record. A handler that needs the organization takes it as an argument, `CurrentTenant(tenant): CurrentTenant` (`src/tenancy.rs`), after the signed-in user: it's the whole `Tenant`, already loaded, so don't query it again, and a domain that isn't an organization's is `404`. Take `Option<CurrentTenant>` where the route also works without one. Middleware after `identify_tenant` takes it the same way, before `request`. `current_tenant_id()` is only for policies and middleware that starts before `identify_tenant`. Every read of a tenant-owned model goes through `Model::scoped(tenant_id)`, with the organization of the request or of the record already loaded (`workflow.tenant_id`); see `database-and-models`.
2. **Soft deletes.** A bound record that's soft-deleted is `404`: `folder.ensure_exists()?` or `if role.deleted_at.is_some() { laravel::abort!(StatusCode::NOT_FOUND); }`. Documents check `document.ensure_is_document()?`.
3. **Authorization.** Through the model's `#[policy]`, never inline checks: `user.authorize(FolderPolicy::manage, &folder).await?` (`403` with the policy's message). Permission-only abilities use `allow_with(user, PermissionName::…, "…")`. Send the same checks to the frontend as `can_*` flags computed with `user.can(...)`.
4. **Validation.** Input structs are `#[laravel::input]`, `#[validate(authenticated)]`, `#[derive(schemars::JsonSchema)]`; take `ValidRequest<T>` (or `Valid<T>`) as the last argument. Checks that need the database build `InvalidInput`, `errors.add("field", crate::tr!("area.key"))` and return `Err(errors.into())` (`422`, shown on the form field).
5. **State conflicts** — the request is allowed but the record's state refuses it (protected role, workflow already started) — are `laravel::abort!(StatusCode::CONFLICT, "…")`.
6. **Status codes are `StatusCode` constants** (`laravel::http::StatusCode`, also in the prelude) wherever code raises an HTTP error (`abort`, `abort!`, `abort_if`, `abort_with`) or declares one, in the route macro's `responses(...)`. Never a bare number: `laravel::abort_if(updated == 0, StatusCode::CONFLICT)?`, not `abort_if(updated == 0, 409)`; `responses(StatusCode::CREATED, StatusCode::UNPROCESSABLE_ENTITY)`, not `responses(201, 422)`. Test assertions keep numbers.
7. **Writes** of more than one row go in `db::transaction(async |_| { … }).await?`. Versioned models change only through `versioned_update()`; routes that edit them add `LockModel::<Model>` and, when the client sends a version, `EnsureVersion::<Model>`.
8. **Impersonation.** Actions that change access, roles, groups, sharing or other people's data add `middleware(forbid_impersonation)`.

## 5. Responses

- Page actions end with a message and go back: `Ok(inertia.flash("message", Message::info(crate::tr!("users.theGroupWasSaved", group = group.name))).back())`. When the page it came from no longer exists (deleting the record it shows), flash and `Ok(redirect!(super::folders_page::handler))`.
- JSON actions and queries return a named `…Response` struct (`EligibleSignatoriesResponse`, `StartWorkflowResponse`) deriving `Serialize` and `JsonSchema`; a message for the user goes in its `message` field.
- Messages are short, plain sentences about what happened, naming the record. Their text lives in `resources/lang/en/<area>.json` (and `dv`), read with `tr!`, or with `text!` for notifications; a new file's name also goes in `namespaces!` in `src/i18n.rs`.
- Links to the app's own pages (notification `path`s, `href`s in props, return URLs) come from the handler, never a hand-written string: the route macro puts `pub fn path(...) -> String` beside each handler, with one argument per placeholder, typed by the model the handler binds for it (`review_page::path(&workflow)`, `folder_page::path(folder)`) or `&str` for a placeholder it binds no model for. Values are percent-encoded, a query is appended by the caller (`format!("{}?v={id}", show_action::path())`), and renaming the handler or changing its placeholders is a compile error.
- Timestamps in props and JSON are `String`s (`created_at.to_string()`); page props carry only what the page shows.

## 6. Doc comments

Each handler gets a one- or two-sentence `///` comment saying what the route does and who may do it ("Renames a folder. Only its owner may."). Prop and response fields get a `///` comment when their meaning isn't obvious from the name. No other comments unless a _why_ is non-obvious.

## 7. After adding or changing a route

1. `cargo build`, then `npm run types:api` to regenerate `resources/js/types/openapi.json` and `api.d.ts`. Pages type their props as `components["schemas"]["…PageProps"]`; queries are called with `api.GET("/path/{param}", …)`.
2. A page needs its component at `resources/js/pages/<Resource>/<Name>.tsx`, or `.component(...)` assertions fail.
3. Feature tests in `tests/<resource>.rs` (see `testing-laravel-rust-apps`): send requests with `.header("Host", &tenant.domain).acting_as(&user)`, and cover the happy path with its database state, `403` without the permission or ownership, `404` from another tenant and for soft-deleted records, and `422` on the offending field. Grant permissions with `app::testing::grant`.
4. `cargo fmt`, `cargo clippy --all-targets`, `cargo test`, `npm run check`.
5. Record the change with `updating-roadmap`: the changelogs for every finished change, and `docs/features.md` and `TODO.md` when it finishes or shrinks a roadmap item.
