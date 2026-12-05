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

Rather than separating the application into broad technical layers such as controllers, services, and repositories, functionality is organised around individual features. Each route acts as an entry point into a focused application slice, keeping request handling, validation, business logic, and response construction close together.

The backend uses custom Rust procedural macros to declare and register routes. These macros provide a declarative interface for defining route paths, middleware, request and response metadata, and OpenAPI documentation.

For example:

```rust
#[get(
    path = "/documents/{document}/download-link",
    group = Web,
    responses(200)
)]
pub async fn handler(
    Params(document_id): Params<uuid::Uuid>,
) -> laravel::Result<Json<DownloadLinkResponse>> {
    // ...
}
```

Routes are registered automatically through compile-time registration, reducing manual routing configuration and keeping route definitions close to their implementations.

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

Tenant identification is based on the incoming request's domain. Tenant context is then used to scope document queries and enforce ownership boundaries.

### Document Storage

Documents are stored in S3-compatible object storage rather than directly in the application database.

The upload lifecycle is designed around presigned URLs:

1. The application initiates an upload and creates a document record.
2. A temporary upload URL is generated.
3. The client uploads the document directly to object storage.
4. Storage notifications are received through a webhook.
5. The application updates the document's upload status and broadcasts an event.

This keeps large file transfers outside the application server's request-handling path.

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
laravel bootstrap_dev
```

`laravel setup` initialises the required storage buckets. It only needs to be run once, provided the environment is configured correctly.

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

Generate models:

```bash
laravel make:model Tenant
laravel make:model TenantUser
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

Run frontend checks:

```bash
npm run check
npm run format:check
npm run build
```

The CI pipeline also runs formatting, linting, type checking, and automated tests.

## Project Status

Paperless is under active development.

The current focus is on establishing a reliable application foundation, including:

- Application and API infrastructure.
- UUID-based identifiers.
- Multi-tenant organisation architecture.
- Tenant identification and membership enforcement.
- Tenant-scoped document access.
- Document upload and storage lifecycle.
- Automated testing and continuous integration.

The next stages will build on these foundations to deliver document previews, approval workflows, signature placement, version history, and audit capabilities.

## Contributing

Paperless is currently a personal development project. Contributions, suggestions, and discussions are welcome as the project evolves.

## License

This project is licensed under the MIT License.
