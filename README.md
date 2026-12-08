<p align="center">
    <img src="https://raw.githubusercontent.com/laravel/art/master/logo-lockup/5%20SVG/2%20CMYK/1%20Full%20Color/laravel-logolockup-cmyk-red.svg" width="300" alt="Laravel for Rust">
</p>

<h1 align="center">Paperless</h1>

<p align="center">
    A self-hosted document management and approval platform.
</p>

<p align="center">
    <em>Manage documents. Coordinate approvals. Maintain accountability.</em>
</p>

---

## About Paperless

Paperless is a self-hosted document management and workflow platform designed to simplify how organisations handle documents that require review, approval, and signatures.

It provides a centralised place to upload, organise, distribute, and manage documents throughout their lifecycle. Rather than relying on email attachments and disconnected approval processes, Paperless aims to make document workflows structured, traceable, and auditable.

Built with a multi-tenant architecture, Paperless is designed to support multiple organisations while keeping their documents, users, and workflows isolated.

### Core Features

- **Document Management** — Upload, store, organise, and retrieve PDF documents.
- **Multi-tenancy** — Separate organisations, memberships, and document ownership within a shared application.
- **Approval Workflows** — Define sequential approval processes with multiple levels of review.
- **Signature Placement** — Specify where signatures and other document annotations should appear.
- **Document Versioning** — Maintain document copies and preserve their history.
- **Audit Trail** — Track document activity and approval decisions.
- **Document Integrity** — Use cryptographic hashes to verify document integrity.
- **Real-time Updates** — Receive notifications when document operations and workflows progress.
- **Light and Dark Themes** — Follows the operating system's preference, with a manual toggle.

These are the intended product capabilities; implementation is ongoing.

## Architecture

Paperless is built around a Rust backend and a React frontend, with Laravel for Rust providing the application framework.

The architecture prioritises strong typing, explicit data ownership, and clear boundaries between application components.

### Technology Stack

| Component               | Technology            |
| ----------------------- | --------------------- |
| Backend                 | Rust                  |
| Application Framework   | Laravel for Rust      |
| Frontend                | React                 |
| Language                | TypeScript            |
| UI Components           | Mantine               |
| Application Bridge      | Inertia.js            |
| Database                | PostgreSQL            |
| Cache / Queue           | Redis                 |
| Object Storage          | S3-compatible storage |
| Local Object Storage    | RustFS                |
| Real-time Communication | Laravel Reverb        |
| API Documentation       | OpenAPI               |
| Frontend API Types      | openapi-typescript    |

### Routing and Vertical Slice Architecture

Paperless uses a route-centric, vertical-slice architecture to organise application functionality.

Rather than separating the application into broad technical layers such as controllers, services, and repositories, functionality is organised around individual features. Each route acts as an entry point into a focused application slice, keeping request handling, validation, business logic, and response construction close together. Handlers live in `src/http/handlers/<feature>/`, one file per route.

This approach provides several benefits:

- **Feature-oriented organisation** — Related functionality stays together rather than being scattered across technical layers.
- **Explicit boundaries** — Each route declares its inputs, middleware, and outputs.
- **Compile-time integration** — Procedural macros handle route registration and contribute metadata for API documentation.
- **Type-safe contracts** — Request and response types feed into OpenAPI generation and TypeScript definitions.
- **Reduced boilerplate** — Route registration and documentation are generated rather than maintained separately.

The goal is to keep the application modular and easy to extend without introducing unnecessary architectural layers.

### Multi-tenancy

Paperless uses an organisation-based tenancy model.

The application separates three primary concepts:

- **Users** represent individual accounts.
- **Tenants** represent organisations or workspaces.
- **Memberships** associate users with tenants.

A user can belong to multiple organisations, with access determined by their membership.

Tenant identification is based on the incoming request's domain. The `identify_tenant` middleware stores the tenant in the request context (read with `tenancy::current_tenant_id()`), and `ensure_tenant_membership` rejects users who are not members of it. Tenant context is then used to scope document queries, stamp `tenant_id` on new records through model `creating` hooks, and enforce ownership boundaries through [`#[tenant_owned]`](#tenant_owned--ensuretenantownership).

### Document Storage

Documents are stored in S3-compatible object storage rather than directly in the application database.

The upload lifecycle is designed around presigned URLs:

1. The application initiates an upload and creates a document record.
2. A temporary upload URL is generated.
3. The client uploads the document directly to object storage.
4. Storage notifications are received through a webhook.
5. The application updates the document's upload status and broadcasts an event.

This keeps large file transfers outside the application server's request-handling path.

## Custom Macros

Paperless extends Laravel for Rust with two small procedural macro crates in `crates/`. They turn cross-cutting concerns (routing, OpenAPI, tenancy, locking, and concurrency control) into declarations that sit next to the code they protect, and the compiler rejects most misuse with a clear error.

### Route decorators (`crates/route-macros`)

Handlers are declared with `#[get]`, `#[post]`, `#[put]`, `#[patch]`, `#[delete]`, `#[head]`, or `#[options]`:

```rust
#[get(
    path = "/documents/{document}/download-link",
    group = Web,
    responses(200),
    middleware(EnsureTenantOwnership::<Document>::new()),
    middleware(LockModel::<Document>::new().ttl(Duration::from_secs(600)))
)]
pub async fn handler(Bound(document): Bound<Document>) -> laravel::Result<Json<DownloadLinkResponse>> {
    // ...
}
```

Each decorator:

- **Registers the route at compile time** through [`inventory`](https://crates.io/crates/inventory). There is no central route file to keep in sync: `src/routes/web.rs` simply mounts every route in a group behind that group's middleware stack.
- **Assigns a route group**: `Web` (tenant users: identify tenant → authenticate → require membership), `Platform` (platform administrators), or `Api`.
- **Attaches per-route middleware** with `middleware(...)`, or removes inherited middleware with `without_middleware(Type)`.
- **Documents the route in OpenAPI**. `Json<T>` responses are detected from the handler's return type. Request bodies, query strings, and Inertia page props are declared with `body = T`, `query = T`, and `props = T`. `responses(...)` lists the success status codes.

The OpenAPI document then feeds `openapi-typescript`, so the React pages are type-checked against the same structs the handlers return.

Arguments are validated at compile time. For example, a missing `path`, an unknown group, a duplicate or out-of-range status code, or an unknown option are all build errors.

### `#[tenant_owned]` + `EnsureTenantOwnership`

Marks a model as belonging to a tenant:

```rust
#[tenant_owned]
#[model(hooks)]
pub struct Document {
    pub id: Uuid,
    pub tenant_id: Uuid,
    // ...
}
```

The macro checks at compile time that the struct has a `tenant_id: Uuid` field, then implements the `TenantOwned` trait. Any `TenantOwned` route model can be guarded with `EnsureTenantOwnership::<T>`. It resolves the bound model and responds with `404 Not Found` when it belongs to a different tenant than the one identified from the request's domain. A `404` rather than a `403` avoids revealing that the resource exists.

Tenant isolation is declared once on the route instead of being repeated as an `if` in every handler.

### `Lockable` + `LockModel`

Every model is `Lockable`. `model.lock(ttl)` returns a distributed cache lock keyed by the model and its primary key (`models:<model>:<id>`).

`LockModel::<T>` applies that lock as route middleware. It acquires the lock before the handler runs and releases it afterwards, even if the handler fails or the client disconnects mid-request. While the lock is held, concurrent requests for the same record get `409 Conflict`. The TTL defaults to five minutes and can be changed with `.ttl(...)`.

### `#[versioned]`

Optimistic concurrency control for models with a `version` column:

```rust
#[versioned]
#[model(hooks)]
pub struct Document {
    #[default]
    pub version: i64,
    // ...
}

#[versioned]
impl Hooks for Document {
    // `updating()` is generated: every model update increments `version`.
}
```

On the struct, the macro checks that there is a `version: i64` field and a primary key, implements the `Versioned` trait, and generates `versioned_update()`. It's a compare-and-swap update: the `UPDATE` only matches the row while its stored version still equals the model's version, and it increments the version in the same statement. That makes it atomic, with no gap between checking and writing:

```rust
let changed = document.versioned_update().original_filename(name).await?;
laravel::abort_if(changed == 0, 409)?; // someone else changed it first
```

On the `Hooks` implementation, the macro generates an `updating()` hook that increments the version on a plain `update!`, and refuses to compile if you write `updating()` yourself, so the increment can't be lost. A plain `update!` does not check the stored version, so use `versioned_update()` for writes that must not overwrite a concurrent change.

`EnsureVersion::<T>` brings the same check to the route, using the route binding the same way `LockModel` and `EnsureTenantOwnership` do. The binding supplies the record's current version. The request body supplies the version the client was editing, as a `version` field. Inertia pages already receive `version` in their props and send it back with the form:

```ts
const form = useForm({ original_filename: document.original_filename, version: document.version });
form.patch(`/documents/${document.id}`);
```

- A missing or invalid `version` fails validation: `422`, or a redirect back with `errors.version` for Inertia forms.
- A stale version gets `409 Conflict`, before the handler runs.

```rust
#[patch(
    path = "/documents/{document}",
    group = Web,
    body = RenameDocumentRequest,
    middleware(EnsureTenantOwnership::<Document>::new()),
    middleware(LockModel::<Document>::new()),
    middleware(EnsureVersion::<Document>::new())
)]
```

Route middleware runs in the order listed, and that order matters here:

1. **Tenant ownership** is checked first, so another tenant's document is a `404` and its version is never revealed.
2. **The lock** comes next, so no other request can change the record between the version check and the handler's write.
3. **The version check** runs last.

The handler still writes with a compare-and-swap, which also protects writes made outside this route.

## Development

### Requirements

- Rust toolchain
- Node.js 24+
- PostgreSQL
- Redis
- Docker and Docker Compose (for local infrastructure)

### Setting Up

Run the following commands:

```bash
laravel migrate
laravel setup
laravel dev_setup
laravel db:seed permissions
laravel settings:defaults --tenants
```

`laravel setup` initialises the required storage buckets. It only needs to be run once, provided the environment is configured correctly. Each command is described under [Application commands](#application-commands).

### Application commands

Run any of these with `laravel <command>`, or `cargo run -- <command>` without the `laravel` CLI. `laravel list` shows every command, and `laravel <command> --help` shows a command's options.

| Command                       | What it does                                                                                                                                                                                                                     | When to run it                                                                                                                                                     |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `migrate`                     | Applies the migrations in `database/migrations`.                                                                                                                                                                                 | After pulling changes that add migrations.                                                                                                                         |
| `setup`                       | Creates the storage bucket named by `AWS_BUCKET` if it's missing, and points its upload notifications at the app's webhook (`/api/webhooks/rustfs`).                                                                             | Once per environment, and again if the bucket or webhook changes.                                                                                                  |
| `dev_setup`                   | Creates the development platform admin (`admin@paperless.org`), the `PAPERLESS` organization on the platform domain with the admin as a member, and 10 development users. Existing records are reused.                           | Local development only.                                                                                                                                            |
| `db:seed permissions`         | Adds every permission in `PermissionName` to the `permissions` table, gives every organization a protected Admin role granting what it's allowed, and assigns that role to every platform admin. Existing rows are left alone.   | After adding a permission. A platform admin must then allow new permissions for existing organizations.                                                            |
| `settings:defaults`           | Stores the built-in defaults as rows: platform notification settings (every notification on every channel: on, and organizations may change it) and platform settings such as `max_pdf_upload_mb`. Fills in only what's missing. | Optional. Everything works without it, because a missing row means the default. Run it to see the defaults stored, or after adding a notification type or setting. |
| `settings:defaults --tenants` | Also stores each organization's settings, such as `documents.per_page`.                                                                                                                                                          | As above.                                                                                                                                                          |
| `settings:defaults --force`   | Also puts values that are already stored back to their defaults.                                                                                                                                                                 | To undo admins' choices across the platform.                                                                                                                       |
| `make:model <Name>`           | Scaffolds `src/models/<name>.rs` with the model and its factory.                                                                                                                                                                 | When adding a model.                                                                                                                                               |

`settings:defaults` never writes organization or member notification settings. A row there is that organization's or member's own choice, and would stop later platform changes from reaching them, so those levels keep inheriting until someone chooses.

### Running the Application

Start the development environment:

```bash
laravel dev
```

The development environment runs the application server, queue worker, Reverb server, Vite development server, and API type generation.

### Quick Commands

Generate migrations:

```bash
laravel make:migration create_tenants_table
laravel make:migration create_tenant_user_table
```

Generate models (a project command that scaffolds `src/models/<name>.rs`):

```bash
laravel make:model Tenant
laravel make:model TenantUser
```

Models keep their factory in the same file. Every model has a factory that creates its own parent records. Pass `.recycle(&tenant)` to build a consistent tree within one tenant:

```rust
let workflow = DocumentWorkflow::factory()
    .has(DocumentWorkflow::levels, DocumentWorkflowLevel::factory()
        .has(DocumentWorkflowLevel::participants, DocumentWorkflowParticipant::factory().count(2)))
    .recycle(&tenant)
    .create()
    .await?;
```

### API Types

Paperless uses OpenAPI to generate TypeScript definitions from its backend routes.

Regenerate API types with:

```bash
npm run types:api
```

Check frontend types with:

```bash
npm run types:check
```

## Testing

Paperless includes automated checks for both the backend and frontend.

Run the Rust test suite:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

Run a specific integration test:

```bash
cargo test --test documents
```

### Test databases

Tests run on SQLite by default. To run them against PostgreSQL instead, set `TEST_DATABASE_URL`. The test runner creates numbered copies of that database (`paperless_test_1`, `paperless_test_2`, …), so the user needs permission to create databases:

```bash
TEST_DATABASE_URL=postgres://paperless:<password>@127.0.0.1:5433/paperless_test cargo test
```

To make PostgreSQL your local default, set `TEST_DATABASE_URL` in `.env` (see `.env.example`). A value set in your shell takes precedence, and an empty one keeps SQLite.

CI runs the suite against both SQLite and PostgreSQL.

Run frontend checks:

```bash
npm run check
npm run format:check
npm run build
```

The CI pipeline also runs formatting, linting, type checking, and automated tests.

## Project Status

Paperless is under active development. See [`todo.md`](todo.md) for the workflow design and the detailed roadmap.

**In place**

- Application, routing, and OpenAPI infrastructure, with generated TypeScript types.
- UUID identifiers throughout.
- Multi-tenant organisations: domain-based tenant identification, membership enforcement, and tenant ownership checks.
- Platform administrator route group.
- Document upload through presigned URLs, storage webhooks, and real-time upload events.
- Tenant-scoped document listing with workflow status counts.
- Distributed model locking and optimistic concurrency control.
- Database schema, models, relationships, and factories for document workflows: levels, participants, fields, comments, recalls, audit logs, and user signature documents.
- Signature placement UI (PDF rendering with Konva), with the workflow builder kept in the browser for now.
- Light and dark themes.
- Automated tests and continuous integration.

**Next**

- Persist workflows from the builder and start them.
- Approve, reject, and recall flows, with notifications and audit logging.
- Signing, signed-document generation, and integrity hashes.
- Document versioning, deactivation, and platform deletion.

## Contributing

Paperless is currently a personal development project. Contributions, suggestions, and discussions are welcome as the project evolves.
