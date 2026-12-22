# Laravel for Rust Application

This is a full-stack Laravel for Rust application with an Inertia + React + TypeScript frontend built from Mantine components.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route groups and their middleware (`web.rs`, `api.rs`, `channels.rs`); each route is declared on its handler.
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — Migrations, written in Rust.
- `resources/js/pages/` — Inertia React page components.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Test frontend: `npm test` (components and logic); `npm run e2e` (end to end against `npm run dev`, also in CI; locally it retakes the screenshots)
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, as "Handlers" below describes. When an operation isn't CRUD on an existing resource, give it a resource module of its own.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious _why_, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Handlers

One route per file in `src/http/handlers/<resource>/`, each with a single `pub async fn handler`, declared with the `route_macros` attributes (`#[get(path = …, group = Web, …)]`). The file suffix says what it returns:

- `_page` — `GET`, renders an Inertia page (`roles_page.rs`, `folder_page.rs`).
- `_action` — `POST`/`PATCH`/`PUT`/`DELETE`, named for the CRUD verb (`store_action.rs`, `update_action.rs`, `destroy_action.rs`); flashes a `Message` and goes back, or returns JSON when the frontend calls it directly.
- `_query` — `GET`, returns JSON for the frontend (`eligible_signatories_query.rs`, `properties_query.rs`).

Operations that aren't CRUD become their own resource module (`role_copies`, `folder_sharing`), never custom verbs. Handlers and middleware take the organization as an argument (`CurrentTenant(tenant): CurrentTenant`, the loaded `Tenant`), never from `current_tenant_id()`. Bound tenant-owned models get `EnsureTenantOwnership`, authorization goes through the model's `#[policy]`, and access-changing actions get `forbid_impersonation`. Link to the app's own pages with the typed `path(...)` the route macro puts beside each handler (`review_page::path(&workflow)`), never a hand-written `"/workflows/{id}/review"`. The frontend does the same with `url` from `@/lib/url`, which takes what `api` takes: `url.GET("/workflows/{document_workflow}/review", { params: { path: { document_workflow: workflow.id } } })` for links, `router` visits and forms. Raise HTTP errors and list a route's `responses(...)` with `StatusCode` constants (`laravel::abort!(StatusCode::CONFLICT, "…")`, `responses(StatusCode::CREATED, StatusCode::UNPROCESSABLE_ENTITY)`), never bare numbers like `409`. After changing routes, run `npm run types:api`. Load the `writing-handlers` skill for the full conventions.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `writing-handlers` — This app's handler conventions: `_page`/`_action`/`_query` file suffixes, the route macro, route groups, tenant scoping, authorization, responses, and regenerating API types.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `testing-frontend` — Vitest component and logic tests beside the code, and the Playwright end-to-end tests in `e2e/` that also take the README's and landing page's screenshots.
- `writing-pages` — Adding a page end to end: the `_page` handler and props, the React component, and the layout — a signed-in page inside `AppLayout`, or a public page listed in `PagesForNoLayout` in `resources/js/app.tsx`.
- `settings-and-notifications` — Adding a setting or notification that organizations (and members) can choose and the platform can set or lock: `ConfigKey` with platform rules, `PlatformConfigKey`, `NotificationType` and `notify`, and when a feature flag fits instead.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
- `updating-roadmap` — Moving finished `TODO.md` items into `docs/features.md`, recording every finished change in `CHANGELOG.md` (and in `resources/changelog/whats-new.md` when people will notice it), and keeping the roadmap and design docs current. Use it whenever a change is finished, or shrinks or adds roadmap work.
