<p align="center">
    <img src="https://raw.githubusercontent.com/laravel/art/master/logo-lockup/5%20SVG/2%20CMYK/1%20Full%20Color/laravel-logolockup-cmyk-red.svg" width="300" alt="Laravel for Rust">
</p>

<h1 align="center">Paperless</h1>

<p align="center">
    Internal PDF approvals on our shared hosted instance.
</p>

<p align="center">
    <em>Organizational workflows. Accountability. An audit trail attached to every signed copy.</em>
</p>

---

## About Paperless

**Paperless replaces expensive enterprise e-sign tooling for internal PDF approvals**, for when you need organizational workflows, accountability and an audit trail you control more than a public signing network.

A PDF is uploaded, sent through ordered levels of approvers from the same organization, and comes back as a signed copy with its audit trail attached. Paperless runs on our shared hosted instance, with each organization's documents, members and workflows kept separate.

### Who it's for

That internal flow is the only one Paperless supports today.

| A good fit                                                                  | Not built for, yet                                            |
| --------------------------------------------------------------------------- | ------------------------------------------------------------- |
| Internal PDF approvals: policies, purchases, payments, sign-offs            | Sending documents to people outside your organization to sign |
| Ordered approval levels, with every decision on record                      | A certificate-based digital signature from each signatory     |
| Accountability inside the organization: roles, permissions, who signed when | Advanced or qualified electronic signatures (eIDAS)           |
| An audit trail attached to every signed copy                                | A public signing network or signer identity checks            |

See [Signature type](#signature-type) for what a Paperless signature does and doesn't prove.

### Hosting

Paperless currently runs on our shared hosted instance. Your organization gets its own address, and its documents, members and workflows are kept separate from every other organization.

If your organization has specific hosting, security or data-residency requirements, contact us to discuss a tailored solution.

### Core Features

- **Document Management** — Upload, store, organise into folders, and retrieve PDF documents; every upload is scanned for malware and checked in a sandbox.
- **Multi-tenancy** — Separate organisations on their own subdomains, with members, roles, groups and permissions kept apart.
- **Approval Workflows** — Sequential levels of approvers, with recalls, cancellations, changing signatories, deadlines and reminders.
- **Signature Placement** — Place each signatory's signature boxes on the pages before the workflow starts.
- **Signed Copies** — Each approved workflow produces a signed copy with its audit trail attached (in English, Dhivehi or both) and a seal; the original is kept as uploaded. Planned: new versions of an approved document, linked to the one they replace.
- **Document Integrity** — SHA-256 hashes, checked before signing and shown with every signed copy.
- **Notifications** — In the app, by email and on Telegram, chosen per organization and per member, with live updates on every page.
- **Plans and billing** — Free and paid plans that limit seats, storage and workflows; requests, bank-transfer payments, monthly invoices with tax, and renewals. Behind a feature flag, off for on-premises deployments.
- **Platform administration** — Organizations, users, plans, billing, features, settings, legal documents and logs, with two-factor sign-in and audited impersonation.
- **Light and Dark Themes** — Follows the operating system's preference, with a manual toggle.

What each does in detail is in [`docs/features.md`](docs/features.md).

### Signature type

Paperless currently supports **electronic signature workflows only**. A signature is an image of the signatory's saved signature, stamped into the PDF after they approve, backed by the workflow's audit trail and SHA-256 fingerprints of the original and of each signature used.

These are **not digital signatures by the people who approved**: no signatory has a certificate or key, and what shows who approved is the audit trail. When [the seal](#the-seal-on-signed-copies) is on, Paperless signs the finished copy itself with a certificate, so a PDF reader shows whether the file was changed since; that says where the copy came from, not who signed it. Nor are they **advanced or qualified electronic signatures** (as defined, for example, by eIDAS), which require signer identity verification and signing keys under the signer's sole control. Check that a simple electronic signature is enough for the documents you put through Paperless.

## How Document Approval Works

An electronic signature workflow takes one PDF through one or more **levels** of signatories, in order. Every signatory in a level must approve before the next level is asked; one rejection ends the workflow. The screenshots below follow a two-level purchase request from upload to signed copy.

### 1. Upload the document

Anyone in the organization can upload a PDF from **Documents**. The browser sends it straight to storage; once storage reports it arrived, Paperless checks that it really is a PDF that opens without a password, within the platform's size limit, and records its SHA-256. Files that fail are deleted and the uploader is told why.

![The documents list with the uploaded purchase request](docs/images/1-documents.png)

### 2. Choose the levels and signatories

From the document's actions, **Configure signature workflow** sets the approval path: named levels (here _Finance_, then _Management_), each with one or more members of the organization. The workflow is a draft until it starts, and can be edited freely.

### 3. Place the signature boxes

On **Place signature fields**, choose a signatory and draw their boxes on the page where they sign. Every signatory needs at least one box before the workflow can start.

![Placing a signature box for each signatory](docs/images/2-signature-placement.png)

### 4. Start the workflow

Starting it asks the first level for signatures. The approvals page shows where the workflow is, who has decided, and its history.

![The approvals page while the first level is waiting](docs/images/3-approvals-pending.png)

### 5. Signatories are notified

Each signatory is told when their level is reached: in the app (the bell, with an unread count, updated live over Reverb) and by email. Platform admins choose which notifications are on, and whether organizations may change them; organizations can likewise let their members choose. The requester also hears when the workflow is approved and when the signed copy is ready.

![The requester's notifications after the final approval](docs/images/5-notification.png)

### 6. Review and sign

A signatory signs with the signature they saved under **Signatures**, drawn there or uploaded as a PNG, and checked before it can be used:

![A saved signature](docs/images/4-saved-signature.png)

On the review page they read the document, see where their signature goes, and **Approve and sign**, or reject it with a reason. When the last signatory of a level approves, the next level is asked.

If something changes after sending, the creator can **recall** the workflow from its approvals page, with a reason its signatories are told. An organization can require approval for recalls, from everyone or selected members: the workflow then waits, with decisions paused, until someone allowed to decide recall requests approves or refuses.

![Reviewing the purchase request before signing](docs/images/6-review.png)

### 7. The signed copy

When the final level approves, Paperless makes the signed copy in the background, and both files can be downloaded from the approvals page with their SHA-256. If making the copy fails, the creator can retry it.

![The approved workflow with its signed copy and original](docs/images/7-approvals-signed.png)

The original is never changed. The signed copy has each signature stamped into its box:

![The signed purchase request](docs/images/8-signed-page.png)

and an audit trail appended as the last pages: the workflow, the original's SHA-256, each signatory's decision with the SHA-256 of the signature they used, and every recorded event, in UTC.

![The audit trail appended to the signed copy](docs/images/9-audit-trail.png)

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

Tenant identification is based on the incoming request's domain: each tenant has its own host, such as `acme.paperless.localhost` locally (see [Setting Up](#setting-up)). The `identify_tenant` middleware loads the tenant for the request (handlers and middleware take it as a `CurrentTenant` argument; policies read its id with `tenancy::current_tenant_id()`), and `ensure_tenant_membership` rejects users who are not members of it. Tenant context is then used to scope document queries, set `tenant_id` on new records (records under a workflow, role or document take it from their parent in model `creating` hooks), and enforce ownership boundaries through [`#[tenant_owned]`](#tenant_owned--ensuretenantownership).

### Document Storage

Documents are stored in S3-compatible object storage rather than directly in the application database.

The upload lifecycle is designed around presigned URLs:

1. The application initiates an upload and creates a document record.
2. A temporary upload URL is generated, signed for the file's declared size and type, so storage refuses any other.
3. The client uploads the document directly to object storage.
4. Storage notifications are received through a webhook.
5. The application checks the file and has ClamAV scan it for malware; until the scan comes back clean, nobody can use it.
6. The application updates the document's upload status and broadcasts an event.

This keeps large file transfers outside the application server's request-handling path.

## Custom Macros

Paperless extends Laravel for Rust with two small procedural macro crates in `crates/`. They turn cross-cutting concerns (routing, OpenAPI, tenancy, locking, and concurrency control) into declarations that sit next to the code they protect, and the compiler rejects most misuse with a clear error.

### Route decorators (`crates/route-macros`)

Handlers are declared with `#[get]`, `#[post]`, `#[put]`, `#[patch]`, `#[delete]`, `#[head]`, or `#[options]`:

```rust
#[patch(
    path = "/documents/{document}",
    group = Web,
    body = RenameDocumentRequest,
    responses(StatusCode::OK),
    middleware(EnsureTenantOwnership::<Document>::new()),
    middleware(LockModel::<Document>::new()),
    middleware(EnsureVersion::<Document>::new())
)]
pub async fn handler(Bound(document): Bound<Document>, request: ValidRequest<RenameDocumentRequest>) -> laravel::Result<Json<RenameDocumentResponse>> {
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

`tests/tenant_isolation.rs` checks it end to end. An admin with every permission in one organization, who also belongs to a second one and owns that organization's records, tries every route that takes an ID against them on the first organization's domain: each must answer `404` or `403` and change nothing. The same test checks that lists, the inbox, notification reads and the documents broadcast channel stay within the organization. A new route that takes an ID belongs in its list.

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
- [mkcert](https://github.com/FiloSottile/mkcert#installation), for trusted local HTTPS certificates

### Setting Up

Locally, Paperless runs over HTTPS behind [Traefik](https://traefik.io/), the same way it runs in production: the platform at `https://paperless.localhost` and each organization on its own subdomain, such as `https://acme.paperless.localhost`. Browsers and most systems resolve every `*.localhost` name to your own machine, so there's nothing to add to `/etc/hosts`.

1. Install mkcert. On Debian or Ubuntu, `libnss3-tools` lets Chrome and Firefox trust its certificates:

    ```bash
    sudo apt install mkcert libnss3-tools   # macOS: brew install mkcert nss
    ```

2. Copy the environment files. `PLATFORM_DOMAIN=paperless.localhost` is the base domain for everything below:

    ```bash
    cp .env.example .env
    cp infra/dev/.env.example infra/dev/.env
    ```

    Give the database's three logins passwords in `infra/dev/.env` (hex: `openssl rand -hex 16`), and put the same `APP_USER_PASSWORD` and `MIGRATION_USER_PASSWORD` in `.env`'s `DATABASE_URL` and `MIGRATION_DATABASE_URL`. See [Database users](#database-users).

3. Create the certificate, before starting Traefik so it picks the certificate up:

    ```bash
    laravel dev:certs
    ```

    This trusts mkcert's local certificate authority (it may ask for your sudo password once) and writes a certificate for `paperless.localhost` and `*.paperless.localhost` to `infra/dev/proxy/certs/`.

4. Start PostgreSQL, RustFS, ClamAV, Mailpit and Traefik, each a Compose project of its own ([`infra/README.md`](infra/README.md#the-projects)):

    ```bash
    infra/dev/compose.sh all up -d
    ```

5. Migrate, provision storage, and seed the development data:

    ```bash
    laravel setup:fresh:dev
    ```

    This runs `dev:certs` (skipped once the certificate exists), `migrate` (as `migration_user`, like `db:seed permissions`), `setup`, `db:seed permissions` (first, so organizations created next have permissions to take), `platform:admin` for `platform.admin@eggbase.net` and `demo.platform.admin@eggbase.net`, `organization:create` for Eggbase (on the platform domain, with the platform admin as its admin) and Acme (`acme.<platform domain>`), both on `Indian/Maldives` time, `user:create` for `admin@acme.localhost` (then made Acme's Admin) and `admin@eggbase.net` (then made Eggbase's Admin, as is `demo.platform.admin@eggbase.net`), `user@eggbase.net` and `demo.user@eggbase.net`, `demo:admin demo.admin@eggbase.net --tenant eggbase`, `demo:users` for ten sample members each in Eggbase and Acme, `demo:names` naming Eggbase (އެގްބޭސް) and its members in Dhivehi, `settings:defaults`, `settings:set two_factor_exempt_emails` with the three demo accounts, `feature:enable` for `registration` and `billing`, `organization:plan eggbase Unlimited`, `feature:enable` for `telegram`, `ops_telegram` and `telegram_server_name`, and `settings:set telegram_server_name testing` in order, and stops at the first failure. Every account's password is `password`. It adds to whatever is in the database; for a clean start run `scripts/migrate.sh migrate:fresh` first, which drops everything (as `app_user`, `laravel migrate:fresh` can't). It refuses to run in production. Each is described under [Application commands](#application-commands).

6. Start the app with `laravel dev` (see [Running the Application](#running-the-application)) and open `https://paperless.localhost`. Every account signs in with the password `password`: `platform.admin@eggbase.net` (platform admin) and `admin@eggbase.net` (Eggbase's Admin) set up two-factor sign-in at their first sign-in; `user@eggbase.net` is a member for whom it's optional; `demo.user@eggbase.net`, `demo.admin@eggbase.net` (Eggbase's Admin, filled in on the sign-in page) and `demo.platform.admin@eggbase.net` (a platform admin and Eggbase's Admin) are exempt.

Locally, `MAIL_MAILER=mailpit` sends every email to the Mailpit container instead of a real inbox, through its send API (Laravel for Rust has no SMTP transport). Set `MAIL_MAILER=log` to write emails to the server log instead.

#### Database users

[`infra/dev/README.md`](infra/dev/README.md) has the local setup step by step: setting up from scratch, starting again and migrating. Locally, as in production ([`infra/production/README.md`](infra/production/README.md)), the app logs in as `app_user`, which reads and writes rows in every table but can't create, alter, drop or truncate one, and migrations log in as `migration_user`, which owns every table. `infra/postgres/create-users.sh` makes both: Postgres runs it on a new volume, and on an existing one `infra/dev/compose.sh database exec postgres /docker-entrypoint-initdb.d/create-users.sh` makes them and hands every existing table to `migration_user` (run it again after changing a password in `infra/dev/.env`). To switch a setup made before the users existed, run `infra/dev/setup-local-database-users.sh`: it adds the two passwords to `infra/dev/.env` if missing, points `.env`'s `DATABASE_URL` at `app_user` and sets `MIGRATION_DATABASE_URL`, backing both files up to a temporary folder first, then recreates the Postgres container (the data stays) and runs the users script. `app_user` gets new tables through default privileges for what `migration_user` creates, so migrate as `migration_user`, never the superuser:

```bash
scripts/migrate.sh                    # migrate, as MIGRATION_DATABASE_URL
scripts/migrate.sh migrate:fresh      # or any command: migrate:status, db:seed permissions, ...
infra/dev/compose.sh app --profile migrate run --rm --build migrate   # from the production image, as production does
```

The last builds the production image, so it's slow. A table created as the superuser by mistake leaves the app with "permission denied" on it until the users script runs again. Tests (`TEST_DATABASE_URL`) still use the superuser, on databases of their own.

#### Local URLs

| URL                                  | Serves                                            |
| ------------------------------------ | ------------------------------------------------- |
| `https://paperless.localhost`        | The `Eggbase` organization and the platform admin |
| `https://acme.paperless.localhost`   | The `Acme` organization                           |
| `https://<slug>.paperless.localhost` | Any organization whose domain is set to that host |
| `https://vite.paperless.localhost`   | The Vite dev server (scripts and hot reload)      |
| `wss://ws.paperless.localhost`       | Reverb, for live updates                          |
| `https://s3.paperless.localhost`     | RustFS, for signed upload and download URLs       |
| `http://localhost:8025`              | Mailpit: every email the app sends, rendered      |

Traefik (`infra/dev/proxy/dynamic.yml`) forwards the app, Vite and Reverb to the processes `laravel dev` runs on your machine (ports 8000, 5173 and 8080), and `s3.` to the RustFS container. It routes on the first label of the host, so `vite`, `ws` and `s3` can't be organization subdomains. The certificate covers one level of subdomains: `acme.paperless.localhost` works, `a.b.paperless.localhost` doesn't.

The app trusts the `X-Forwarded-*` headers Traefik sends only from the addresses in `TRUSTED_PROXIES`, so it knows requests used HTTPS and builds `https://` links.

#### Troubleshooting

- **Certificate warning:** the certificate was created after Traefik started. Run `infra/dev/compose.sh proxy restart traefik`. If the warning stays, restart the browser so it reloads mkcert's authority.
- **`502 Bad Gateway`:** Traefik can't reach the app or a dev server. Check that `laravel dev` is running, and that a firewall such as `ufw` allows connections from Docker to ports 8000, 5173 and 8080.
- **Port 443 is in use**, or rootless Docker can't bind it: free the port. The URLs assume 443.
- **Uploads or `laravel setup` fail to reach storage:** the app connects to `https://s3.paperless.localhost` itself, so your system resolver, not only the browser, must resolve `*.localhost`. Check with `getent hosts s3.paperless.localhost` (systemd-resolved does this by default).

### Prefilled sign-in

A platform-only feature fills in the platform domain's sign-in page with one account (organizations' sign-in pages are never filled in), the same way in every environment: set **Prefilled sign-in email** and **Prefilled sign-in password** under **Platform settings**, then switch on **Prefilled sign-in** under **Features** (or `feature:enable sign_in_prefill`). The form is filled only while the feature is on and both are set. `demo:admin <email> --tenant <slug> [--password <password>]` does all of this in any environment, staging included: it creates the account if needed as that organization's Admin (not a platform admin, so it can add people and run the signing flow), sets the given password (or a random one, kept by later runs), puts both in the settings and switches the feature on. It refuses a platform admin's email. Sample members come from `demo:users --tenant <slug> --count <n>`, in any organization. The organization must be the one on the platform domain, since only that sign-in page is filled in. Run `db:seed permissions` afterwards if the organization is new. `setup:fresh:dev` runs both. Anyone who opens the platform's sign-in page can read them, so on any server use a throwaway account, never a platform admin. The demo account is an organization Admin, so it needs two-factor sign-in like any other until its email is in **Accounts exempt from two-factor sign-in** (`two_factor_exempt_emails`); list it there, or the first visitor to set it up locks everyone else out.

### Self-service sign-up

While the platform-only `registration` feature is on, anyone can create an account and an organization from the landing page on the platform domain. It's off by default; switch it on for a demo instance under **Features** in the platform admin area, or with `feature:enable registration` (`docker compose run --rm app feature:enable registration` on the server), and leave it off where organizations are set up by a platform admin.

1. **Account:** name, email and password. A six-digit code is emailed to the address (locally it's in Mailpit at `http://localhost:8025`, or in the server log with `MAIL_MAILER=log`).
2. **Confirm email:** the code expires after 10 minutes, and after 5 wrong tries a new one must be sent.
3. **Organization:** its name becomes its subdomain: `Northwind Traders` gets `https://northwind-traders.<platform domain>`. The page checks the address as you type. Names with fewer than 3 letters or digits, names already in use, and reserved ones such as `www`, `api`, `vite`, `ws` and `s3` are refused.

Nothing is saved until the last step. Then the account, the organization (with every permission, and the new account holding its Admin role) and the membership are created together, and a single-use link signs the person in on their organization's own subdomain.

When it's off, every `/register` route answers `404`, and the landing and sign-in pages don't offer it. Sign-up never runs on an organization's own domain.

Run any of these with `laravel <command>`, or `cargo run -- <command>` without the `laravel` CLI. `laravel list` shows every command, and `laravel <command> --help` shows a command's options.

| Command                                             | What it does                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | When to run it                                                                                                                                                     |
| --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `migrate`                                           | Applies the migrations in `database/migrations`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | After pulling changes that add migrations.                                                                                                                         |
| `setup`                                             | Creates the storage bucket named by `AWS_BUCKET` if it's missing, and points its upload notifications at the app's webhook (`/api/webhooks/rustfs`).                                                                                                                                                                                                                                                                                                                                                                                                                                             | Once per environment, and again if the bucket or webhook changes.                                                                                                  |
| `mail:test <address>`                               | Sends a test email through the configured mailer, straight away. Warns when the mailer is `log` or `mailpit`, which deliver to no real inbox.                                                                                                                                                                                                                                                                                                                                                                                                                                                    | After setting up a mail provider, or when email seems not to arrive.                                                                                               |
| `dev:certs`                                         | Trusts mkcert's local certificate authority and writes a certificate for `PLATFORM_DOMAIN` and its subdomains to `infra/dev/proxy/certs/`, for Traefik. Skips if one exists; `--force` replaces it. Refuses to run outside `APP_ENV=local`.                                                                                                                                                                                                                                                                                                                                                      | Once per machine, before starting Traefik, or after changing `PLATFORM_DOMAIN`.                                                                                    |
| `dev:workflow-races`                                | Races workflow actions against each other on the real database (the last two approvals of a level, the same approval twice, an approval and a rejection, two starts, two new workflows for one document, discarding a draft while it starts, a recall and an approval, two recalls, and removing signatories while others approve), each call committing on its own connection, and checks every outcome. Runs each race 20 times (`--rounds` to change), deletes everything it made, and exits `1` if any round failed. Refuses to run outside `APP_ENV=local`.                                 | After changing how workflows start or decide. Automated tests can't catch these races: each runs in one uncommitted transaction.                                   |
| `setup:fresh:dev`                                   | Runs `dev:certs`, `seal:generate`, `migrate`, `setup`, `db:seed permissions`, `platform:admin`, `organization:create` for Eggbase and Acme, `user:create` and `demo:admin` for the eggbase.net accounts (password `password`), `demo:users` for Eggbase and Acme, `demo:names` for Eggbase, `settings:defaults`, `settings:set two_factor_exempt_emails` (the demo accounts), `feature:enable` for `registration`, `telegram`, `ops_telegram` and `telegram_server_name`, and `settings:set telegram_server_name testing` in order, stopping at the first failure. Refuses to run in production. | To set up a new local environment.                                                                                                                                 |
| `demo:admin <email> --tenant <slug>`                | Creates the demo account as the organization's Admin, points Prefilled sign-in at it with `--password` (or a random one, kept by later runs) and switches it on. The organization must be on the platform domain; platform admins are refused.                                                                                                                                                                                                                                                                                                                                                   | Locally (through `setup:fresh:dev`) and on staging.                                                                                                                |
| `user:create <email> --name <name> --tenant <slug>` | Creates an account as a member of the organization with no roles, with `--password` (or a random one, printed once). An existing account is only added to the organization.                                                                                                                                                                                                                                                                                                                                                                                                                      | Locally (through `setup:fresh:dev`) and on staging.                                                                                                                |
| `user:reset-two-factor <email>`                     | Turns off someone's two-factor sign-in, signs them out everywhere and emails them, for when they've lost their app and their recovery codes. The only way to reset a platform admin's.                                                                                                                                                                                                                                                                                                                                                                                                           | When someone is locked out; check who they are first.                                                                                                              |
| `demo:users --tenant <slug>`                        | Adds `--count` (default 10) sample members with made-up names to any organization, with emails made from their names at its domain, or at `--email-domain` (`jane.doe@acme.localhost`, numbered if taken). `setup:fresh:dev` uses `eggbase.net` for Eggbase and `acme.localhost` for Acme.                                                                                                                                                                                                                                                                                                       | Locally (through `setup:fresh:dev`) and on staging.                                                                                                                |
| `demo:names --tenant <slug> --name <name>`          | Adds Dhivehi to the organization's languages if it isn't there, names the organization `--name` in Dhivehi, and gives each member without a Dhivehi name a made-up one, so workflows can be tried with Dhivehi audit trails. Names already written are kept.                                                                                                                                                                                                                                                                                                                                     | Locally (through `setup:fresh:dev`) and on staging.                                                                                                                |
| `setup:fresh:prod <email>`                          | Runs `setup`, `seal:generate`, `settings:defaults`, `settings:set telegram_server_name ""`, `platform:admin <email> --name …`, `db:seed permissions` and `feature:list` in order, stopping at the first failure. Migrations are `deploy.sh`'s, as `migration_user`. Leaves every feature as it is (all off on a new server).                                                                                                                                                                                                                                                                     | Once, on a new server.                                                                                                                                             |
| `organization:create <name>`                        | Creates an organization (`--slug`, `--domain`, and `--timezone`, an IANA name, UTC when left out) allowed every permission, with its Admin role held by every platform admin and by `--admin <email>`, an existing user who also becomes a member. Leaves an existing slug alone, apart from `--admin`. Needs `db:seed permissions` first.                                                                                                                                                                                                                                                       | From setup scripts; the **Organizations** page does the same.                                                                                                      |
| `db:seed permissions`                               | Adds every permission in `PermissionName` to the `permissions` table, gives every organization a protected Admin role granting what it's allowed, and assigns that role to every platform admin. Existing rows are left alone.                                                                                                                                                                                                                                                                                                                                                                   | After adding a permission. A platform admin must then allow new permissions for existing organizations.                                                            |
| `settings:defaults`                                 | Stores the built-in defaults as rows: platform notification settings (each notification's default on each channel, which organizations may change) and platform settings such as `max_pdf_upload_mb`. Fills in only what's missing.                                                                                                                                                                                                                                                                                                                                                              | Optional. Everything works without it, because a missing row means the default. Run it to see the defaults stored, or after adding a notification type or setting. |
| `settings:set <key> <value>`                        | Sets one platform setting with the same checks as **Platform settings**: text as given (`""` empties it), numbers and `true`/`false` as JSON. An unknown key lists the keys.                                                                                                                                                                                                                                                                                                                                                                                                                     | From setup scripts, or when the platform area isn't at hand.                                                                                                       |
| `settings:defaults --force`                         | Also puts values that are already stored back to their defaults.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | To undo admins' choices across the platform.                                                                                                                       |
| `make:model <Name>`                                 | Scaffolds `src/models/<name>.rs` with the model.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | When adding a model.                                                                                                                                               |
| `storage:audit`                                     | Lists files in organizations' `documents/` folders in storage with no document, and uploaded documents whose file is gone. Changes nothing; `--alert` also tells the ops group. Runs daily at 03:00 UTC.                                                                                                                                                                                                                                                                                                                                                                                         | When a download fails, or after restoring a backup.                                                                                                                |
| `signing:check`                                     | Lists approved workflows still without a signed copy 15 minutes after approval; `--retry` tries each again now, `--alert` tells the ops group. Runs daily at 03:30 UTC.                                                                                                                                                                                                                                                                                                                                                                                                                          | When a signed copy doesn't appear.                                                                                                                                 |
| `seal:generate`                                     | Makes the key and self-signed certificate that seal signed copies (`--name`, `--organization`, `--years`, 10 by default), unless they're already there; `--replace` deletes them and makes new ones                                                                                                                                                                                                                                                                                                                                                                                              |
| `seal:check`                                        | Shows what seals signed copies and checks that it can                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `signing:samples`                                   | Saves a sample signed page and audit trail, with names in Latin, Greek, Cyrillic and Thaana, under `samples/signing/` in the bucket; `--copy-to <file>` also writes it locally. Refused in production.                                                                                                                                                                                                                                                                                                                                                                                           | To check how signed copies print.                                                                                                                                  |

`settings:defaults` never writes organization or member notification settings. A row there is that organization's or member's own choice, and would stop later platform changes from reaching them, so those levels keep inheriting until someone chooses.

### Running the Application

Start the development environment:

```bash
laravel dev
```

The development environment runs the application server, queue worker, scheduler (`schedule:work`), Reverb server, Vite development server, and API type generation.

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

### Frontend tests

Components and logic are tested with Vitest, in a simulated browser, beside the code they test (`resources/js/**/*.test.tsx`). CI runs them:

```bash
npm test             # once
npm run test:watch   # again on every change
```

### End-to-end tests and screenshots

The end-to-end tests (`e2e/`, Playwright) take one purchase request from upload to signed copy against the local app, as the people involved would, in English and then in Dhivehi, and check the landing page's tour. Along the way they take the screenshots in `docs/images` and `public/images` (used by the landing page). CI runs them too, without saving screenshots, on a stack of its own (the End to end job). Locally they run in your installed Chrome (or set `CHROME_PATH` to another Chromium-based browser, such as `/snap/bin/chromium`):

```bash
npm run dev     # in another terminal, with the queue worker
npm run e2e
```

They run in an organization of their own, Kashikeyo Inc. (`https://kashikeyo.paperless.localhost`), which the first run makes. The requester and the two signatories are ordinary members (`nadha@`, `zahir@` and `shifa@kashikeyo.example`, password `password`); an admin, `office@kashikeyo.example`, only sets the organization up and is in no screenshot. The landing page is taken on the platform domain, `https://paperless.localhost` (`APP_URL`). Each run adds two documents and two workflows, which documents can't be deleted, so take the screenshots you mean to keep in a fresh database. `LANGUAGES=dv` (or `en`) runs one language only; `SCREENSHOTS=off` runs the tests without saving any.

Every screenshot, in both languages and with the whole finished landing page, also goes to `screenshots/`, which git ignores, and a failed test leaves a trace in `test-results/` (`npx playwright show-trace …`). `docs/images` has the English ones for this README, and `public/images/en` and `public/images/dv` the landing page's: the app's screens in `light/` and `dark/`, which the landing page picks by its own colour scheme, and the signed PDF's pages, which are paper in either. Dhivehi needs the development server: built assets always show English.

## Email in production

Locally, email goes to Mailpit. Production needs a real provider; Laravel for Rust supports two:

- **Resend:** set `MAIL_MAILER=resend` and `RESEND_API_KEY`. No other setup.
- **Amazon SES:** enable the `ses` feature of `laravel-rust` in `Cargo.toml`, then set `MAIL_MAILER=ses` and the usual `AWS_DEFAULT_REGION`, `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` (or an IAM role).

Either way, set `MAIL_FROM_ADDRESS` to an address on a domain verified with the provider, and `APP_NAME` to the name people should see. Then check it:

```bash
laravel mail:test you@example.com
```

`mail:test` sends straight away rather than through the queue, so a wrong key or unverified domain fails on the spot. `setup` warns when `APP_ENV=production` still uses the `log` or `mailpit` mailer, since those accept every email and deliver none. Queued emails also need a running queue worker.

## Deploying to a server

`infra/production/` runs Paperless on one Linux server with Docker Compose. Traefik serves HTTPS with a wildcard Let's Encrypt certificate, and the stack includes the app, a queue worker, a scheduler, Reverb, PostgreSQL, RustFS, ClamAV and nightly backups, in Compose projects by how often they change: a deploy replaces only the app's ([`infra/README.md`](infra/README.md#the-projects)). Email goes through Resend. The `Dockerfile` at the root builds one image whose command picks the role: no command serves the app, `queue:work` works the queue, `schedule:work` runs scheduled tasks (such as checking stalled uploads every five minutes) and `reverb:start` runs Reverb.

| Address                | Serves                                       |
| ---------------------- | -------------------------------------------- |
| `https://DOMAIN`       | The landing page and platform admin          |
| `https://<org>.DOMAIN` | Each organization                            |
| `https://ws.DOMAIN`    | Reverb, for live updates                     |
| `https://s3.DOMAIN`    | RustFS, for signed upload and download links |

### Before you start

- **A server** (x86/amd64) with Docker and ports 80 and 443 open. [`infra/production/README.md`](infra/production/README.md) lists every port the server needs, so you can close the rest. It never compiles anything: GitHub Actions builds the image and the server pulls it, so 4 GB of memory is plenty for the whole stack.
- **Pulling the image.** The image is published to `ghcr.io/zxeenu/paperless`. While the repository is private, so is the image: create a GitHub personal access token with only `read:packages`, and on the server run `docker login ghcr.io -u <github user>` once with it as the password.
- **Cloudflare DNS:** two A records pointing at the server, `DOMAIN` and `*.DOMAIN`, both **DNS only** (grey cloud). Then an API token with _Zone → DNS → Edit_ on that zone, which Traefik uses to prove the domain to Let's Encrypt. Let's Encrypt only issues wildcard certificates that way.
- **Resend:** a verified sending domain and an API key.

### First deploy

```bash
git clone <this repository> paperless && cd paperless/infra/production
cp database/.env.example database/.env # the database's three passwords: openssl rand -hex 32
cp .env.example .env                   # fill in every value; APP_USER_PASSWORD as in database/.env
./deploy.sh deploy-2026-12-09          # a published tag (below): start the database, migrate, start
./compose.sh proxy logs -f traefik     # wait for the certificate: "Register..." then no ACME errors

docker compose run --rm app setup:fresh:prod you@example.com --name "Your Name"
docker compose run --rm app mail:test you@example.com
```

`deploy.sh` starts the database first, from its own project ([The database](#the-database)); on its new volume Postgres creates the two users itself. `setup:fresh:prod` sets up storage, the certificate that [seals signed copies](#the-seal-on-signed-copies) and the default settings, creates you as platform admin (printing a random password once) and lists the features, which all start off; switch them on under **Features** when you want them. Sign in at `https://DOMAIN/login`, change it through _Forgot password?_ if you like, and create organizations under **Organizations**. Each one lives at `https://<subdomain>.DOMAIN`.

### Updating

Release by pushing a tag that starts with `deploy-`, from your machine:

```bash
git tag deploy-2026-12-09 && git push origin deploy-2026-12-09
```

The **Publish** workflow builds that commit and pushes `ghcr.io/zxeenu/paperless:deploy-2026-12-09` (also tagged with the short commit). The first build takes a while; later ones reuse GitHub's build cache. Once it's green, on the server:

```bash
cd paperless && git pull && infra/production/deploy.sh deploy-2026-12-09
```

`git pull` only brings compose and Traefik changes; the code comes in the image. `deploy.sh` pulls the image, puts up the maintenance page, stops the queue worker and scheduler, runs migrations and the permissions seeder, then replaces the app's containers, waits for them to become healthy and takes the page down (it stays up if anything fails; `infra/production/maintenance.sh` switches it by hand); the database, storage, ClamAV and Traefik are projects of their own and keep running. Only then does it record the tag as `IMAGE_TAG` in `.env`, so later `docker compose` commands use the same image. It keeps the five newest images on disk; the registry keeps them all. Running uploads and in-flight requests get the server's shutdown grace period. Nothing about the domain is built into the image: Reverb's public address comes from `.env` at runtime, so changing `DOMAIN` or `REVERB_APP_KEY` needs only `docker compose up -d`.

### Rolling back

```bash
infra/production/deploy.sh deploy-<an earlier day>
```

Migrations only go forward, so an older build runs against the newer schema. That works as long as the newer migrations only added tables and nullable columns. If they changed anything else, restore the backup taken before the deploy (`docker compose exec backup backup` before deploying, then [Restoring](#restoring)).

### Building on the server

Without GitHub Actions, build on the server itself (it needs about 4 GB of memory for the Rust release build):

```bash
BUILD_LOCALLY=1 infra/production/deploy.sh deploy-<name>
```

### Other hosts

`infra/production/` is one way to run Paperless, not the only one. The image is an ordinary container configured entirely through environment variables, so it also runs on Fly.io, Railway, Kubernetes, ECS or Laravel Cloud. Give the queue worker, the scheduler and Reverb their own processes with `queue:work`, `schedule:work` and `reverb:start` (run one scheduler, or a cron entry for `schedule:run` every minute), and point health checks at `/up`. Wherever it runs:

- **Wildcard subdomains.** Each organization lives at `<org>.DOMAIN`, so the host must route `*.DOMAIN` to the app and serve a wildcard certificate for it. Traefik and Cloudflare do that here; check that a managed platform can before choosing it.
- **Trusted hosts.** In production, Paperless answers only `PLATFORM_DOMAIN`, its subdomains and the hosts in `TRUSTED_EXTERNAL_DOMAINS`. List there the name the storage webhook uses to reach the app (`app` in this Compose setup), or leave it empty if the webhook arrives on the public domain.
- **Reverb's public address.** Browsers connect to `REVERB_PUBLIC_HOST`, `REVERB_PUBLIC_PORT` and `REVERB_PUBLIC_SCHEME` with `REVERB_APP_KEY`, read when the app starts. With a managed Reverb, such as Laravel Cloud's, set them to its values.
- **Storage must be RustFS.** Paperless learns that an upload finished from RustFS's webhook, which `setup` configures. RustFS can run anywhere the app can reach it, but S3, Cloudflare R2 or other object storage would need their own upload events wired to the app, and a different `setup`. This is the one part that needs code to change.

### Security notes

- **Traefik never touches the Docker socket.** It reads container labels through `docker-api`, a socket proxy on an internal network that allows only container lists and events. A read-only socket mount would still expose the whole Docker API, which amounts to root on the host.
- **Storage CORS allows any origin.** RustFS accepts only exact origins or `*`, and organization subdomains are created at runtime, so it has to be `*`. In that mode RustFS never sends credentials. A signed URL is the only thing that grants access, and it expires.
- **The RustFS console** listens only on the server's loopback: `ssh -L 9001:127.0.0.1:9001 server`, then open `http://localhost:9001`.
- **Queue and cache run in PostgreSQL.** That's enough for a small deployment. Watch queue delays (`SELECT count(*), min(available_at) FROM jobs`) and database load as usage grows.

### The database

PostgreSQL runs in its own Compose project, `infra/production/database/`, set up before the rest and left running across deploys: `deploy.sh` and `restore.sh` start it first (`./compose.sh database up -d --wait` from `infra/production` does the same by hand). Its settings are in `database/.env`, apart from the main `.env`, which never holds the superuser's password. The app's services reach it as `postgres` on the `paperless-database` network, which only they and the database are on and which has no internet access.

Three logins, made by `infra/postgres/create-users.sh`, which Postgres runs by itself on a new volume:

| Login            | Used by                                                                                 | Can                                                                                                                                                                                                                                                                    |
| ---------------- | --------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `paperless`      | Only the users script                                                                   | Everything (the superuser).                                                                                                                                                                                                                                            |
| `migration_user` | Migrations, `db:grants` and `db:seed permissions` in `deploy.sh`, and restores          | Owns the database and every table, so it can create, alter, drop and truncate them. No limits, so long migrations finish.                                                                                                                                              |
| `app_user`       | The app, queue worker, scheduler, Reverb and nightly backups (`DATABASE_URL`, `PGUSER`) | Read every table. Add, change and delete rows in the rest, but only add to the audit tables and only read `migrations` (`db:grants`). Owns nothing. Its statements time out after 30s, locks after 5s, idle transactions after 60s, and it has at most 50 connections. |

New tables give `app_user` only `SELECT`, through default privileges for whatever `migration_user` creates. `db:grants`, run as `migration_user` after every migration (`deploy.sh`, `restore.sh`, `setup:fresh:dev`, `scripts/migrate.sh`), gives it the rest table by table, then checks every table and fails, naming it, where `app_user`'s privileges differ. A table the superuser created is one it can't fix, so anything that creates tables runs as `migration_user`. Migrations and restores never run as the superuser. `deploy.sh` and `restore.sh` read its password from `database/.env` and pass it to one command at a time; no running container holds it.

`deploy.sh` and `restore.sh` also run the users script every time, after starting the database: it's safe to repeat, so both users always exist with the passwords in `database/.env`, `migration_user` owns anything the superuser made, and `app_user` has its limits; `db:grants` follows the migration. To change a password, change it in `database/.env` (and `APP_USER_PASSWORD` in `.env` to match) and deploy; or run the script by hand with `docker compose -f database/docker-compose.yml exec postgres /docker-entrypoint-initdb.d/create-users.sh`, then `docker compose up -d`.

**On a server set up before the database had its own project:** create `database/.env` with two new passwords (the old `POSTGRES_PASSWORD` isn't needed, since the volume exists), put `APP_USER_PASSWORD` in `.env` in place of `POSTGRES_PASSWORD`, and run `./deploy.sh` as usual. It stops the main project's old Postgres container first (two servers on one volume would corrupt it), the database project takes over the same volume, `paperless-production_postgres-data`, and the users script creates both users and hands the existing tables to `migration_user` before migrating. Compose warns once that the volume wasn't created by the database project; that's expected.

### Backups and restoring

The `backup` container (`infra/production/backup/`) takes one backup a night at `BACKUP_HOUR` (default 2) in `OPS_TIMEZONE`: `pg_dump` of the database first, then a mirror of the bucket, both into one [restic](https://restic.net) snapshot. Dumping first means every file a record points at is in the same snapshot. restic encrypts everything before it leaves the server, sends only what changed since the last snapshot, and keeps one snapshot a day for 30 days and one a month for a year. On Sundays it also reads back a tenth of the stored data to check it. A failed backup alerts the ops group on Telegram. So does a backup that isn't configured: until `BACKUP_REPOSITORY` and `BACKUP_PASSWORD` are set, nothing is backed up. Each successful backup is recorded in the database: the daily heartbeat says when the last one finished, and the app alerts the ops group when none has finished in 26 hours, which also catches a backup container that stopped running.

**Setting it up.** The repository must live off this server, and ideally with another provider than the server's, so losing the server or its account doesn't take the backups with it. Any S3-compatible storage works; the example is Cloudflare R2, which charges nothing for downloads, so a restore is free:

1. In the Cloudflare dashboard, under **R2**, create a bucket (say `paperless-backups`) in **Standard** storage, located near the server. Not Infrequent Access: it charges for every read, and the weekly check and every restore read the data back.
2. Under **R2 → Manage API tokens**, create a token with **Object Read & Write**, limited to that bucket. Note its access key ID and secret, and your account ID.
3. Set in `infra/production/.env`:

```bash
BACKUP_REPOSITORY=s3:https://<account id>.r2.cloudflarestorage.com/paperless-backups
BACKUP_PASSWORD=<openssl rand -hex 32; store it in your password manager too>
BACKUP_ACCESS_KEY_ID=<the token's access key ID>
BACKUP_SECRET_ACCESS_KEY=<the token's secret access key>
BACKUP_REGION=auto
```

Then `docker compose up -d backup` and take the first one by hand:

```bash
docker compose exec backup backup            # creates the repository the first time
docker compose exec backup restic snapshots  # every snapshot, newest last
docker compose logs backup                   # the nightly runs
```

**Keep `BACKUP_PASSWORD` somewhere other than the server.** It's the only key to the backups: if the server is lost along with it, so are they.

Disk: the `backup-staging` volume holds last night's dump and a full copy of the bucket, so the server needs room for the bucket twice.

#### Restoring

`restore.sh` replaces the database and the bucket with a snapshot, migrates, runs `setup`, starts the stack and runs `storage:audit` and `signing:check`, timing each step:

```bash
cd infra/production
./restore.sh deploy-2026-12-09            # the latest snapshot, running that build
./restore.sh deploy-2026-12-09 1a2b3c4d   # a particular snapshot, from restic snapshots
BUILD_LOCALLY=1 ./restore.sh deploy-2026-12-09   # build that tag here instead of pulling it, as deploy.sh can
```

The tag is the build to run: the one that was live when the snapshot was taken, or newer (migrations only go forward). It asks before replacing anything. Where something else holds port 80, `PROXY_HTTP_PORT` moves Traefik's plain HTTP elsewhere (it only redirects to HTTPS); production leaves it at 80. While it refills the bucket, RustFS's upload notifications are off, so restored files don't each call the app. The database is dropped and recreated, not merged.

#### Rehearsing a restore

Rehearse on a separate machine, never on the production server, and write down how long each step took (`restore.sh` prints it) and anything that surprised you.

1. Set up a server as in [First deploy](#first-deploy), up to and including `cp .env.example .env`, with a rehearsal domain (say `restore-test.example.com`) and its own Cloudflare records. Copy `database/.env.example` to `database/.env` with new passwords. Use the production values for `BACKUP_*`, `RUSTFS_*` and `APP_KEY` (sessions and anything encrypted with it need the same key), and leave `TELEGRAM_*` empty.
2. `REHEARSAL=1 ./restore.sh <the production tag>`. A rehearsal starts only the app and Reverb: no queue worker, scheduler or backup container, so restored jobs never email or message real people and nothing is written to the repository. Don't start them there.
3. Check: both checks at the end pass; the snapshot's time is what you expected (`docker compose run --rm --no-deps backup restic snapshots`); the platform admin can sign in at `https://<rehearsal domain>/login`; a signed copy downloads, opens, and its SHA-256 matches the one shown in its properties. Organizations on their own subdomains keep their production domains, so reach them by adding the production hostnames to the machine's `/etc/hosts`, or check them from the platform area.
4. Record the result (date, snapshot, size, time for each step, total) wherever you keep operations notes, then destroy the machine and its volumes.

The recovery point is up to a day (the nightly backup); the recovery time is what the rehearsal measured, plus setting up a server.

### Changing the storage webhook token

RustFS authenticates each upload notification with `RUSTFS_WEBHOOK_TOKEN`, and the app checks it. Outside local development the app refuses to start if the token is shorter than 32 characters or still the `.env.example` value. To change it without missing an upload:

1. In `infra/production/.env`, move the current token to `RUSTFS_WEBHOOK_TOKEN_PREVIOUS` and put a new one (`openssl rand -hex 32`) in `RUSTFS_WEBHOOK_TOKEN`.
2. From `infra/production`, `docker compose up -d && ./compose.sh storage up -d`. The app accepts both tokens, and RustFS restarts sending the new one; notifications it queued before restarting still carry the old one.
3. Once uploads complete normally (a few minutes), empty `RUSTFS_WEBHOOK_TOKEN_PREVIOUS` and run `docker compose up -d` again (the app only; RustFS no longer uses the old token). An upload whose notification was refused meanwhile is still finished by the stale-upload check within five minutes.

### Malware scanning

Every upload (documents, signatures and logos) is scanned by ClamAV before anyone can use it. The production Compose file runs `clamav/clamav` on the private network only, with freshclam keeping its signatures current, and the app streams each stored file to it (`CLAMAV_ADDRESS`, default `clamav:3310`); files never leave the server.

- **While it's down or starting** (loading signatures takes a few minutes, and it needs 1–2 GB of memory), uploads wait, shown as "Checking for viruses…", and are never treated as clean. A scan that keeps failing alerts the ops group, and the stale-upload check tries it again every half hour, so they become available once it's back. Without `CLAMAV_ADDRESS`, production keeps every upload waiting; development completes them unscanned.
- **Infected files** are moved under their organization's `tenants/<organization id>/quarantine/` in the bucket, where nothing serves them, and kept `QUARANTINE_RETENTION_DAYS` (default 30) for a look before a daily job deletes them. The uploader is told, the ops group alerted, the organization's admins see it on the Organization page, and the uploader's log records it.
- **Size limits:** clamd answers "size limit exceeded" for files past its `StreamMaxLength`, which counts as a failed scan, not a clean one. If you raise the platform's maximum upload size, raise clamd's `StreamMaxLength`, `MaxScanSize` and `MaxFileSize` above it (mount your own `clamd.conf` at `/etc/clamav/clamd.conf`).
- **Signature updates:** freshclam needs to reach ClamAV's mirrors (`database.clamav.net`, HTTPS). If it can't, clamd keeps scanning with the signatures it has.

### Upload sandbox

Uploaded PDFs, signatures and logos are opened in a separate process, never in the queue worker itself: the app runs its own binary as `paperless sandbox:inspect` to check signatures and logos, as `paperless sandbox:document` to check an uploaded PDF and strip its scripts, automatic actions and attached files in one go, and as `paperless sandbox:sign` to make signed copies, with no environment (so no secrets) and limits on memory and CPU time. A crafted file that crashes the parser, uses too much memory or takes too long is refused as damaged, and the worker carries on.

- `UPLOAD_SANDBOX_MEMORY_MB` (default 1024, at least 256): the most memory one check or signing may use. Raise it if large, legitimate PDFs are refused as damaged or fail to sign.
- `UPLOAD_SANDBOX_SECONDS` (default 30): the most CPU time, and the longest wall-clock time, one check or signing may take.
- Nothing else to deploy: the child is the same binary, so the Docker image needs no changes.

### The seal on signed copies

Paperless can sign every signed copy with its own certificate (PAdES, the standard for signatures in PDFs), so a PDF reader shows whether the file was changed since. It's on with `SEAL_PROVIDER=certificate`, as in both `.env.example` files, and off without it. Copies made before stay as they are.

`setup:fresh:dev` and `setup:fresh:prod` make the key and certificate, and leave them alone if they're already there. On a server set up before this, or to name your company in the certificate:

```bash
docker compose run --rm app seal:generate --name "Paperless" --organization "Your company" # add --replace for new ones
# SEAL_PROVIDER=certificate in .env, then:
docker compose up -d
docker compose run --rm app seal:check
```

In development, use `laravel seal:generate` and `laravel seal:check`. `laravel signing:samples --copy-to sample.pdf` makes a sealed PDF to look at, and `pdfsig sample.pdf` (from `poppler-utils`) checks it.

- **What readers show:** the certificate is self-signed, so a reader says the file is unchanged but the signer isn't known or trusted, until the person trusts the certificate (`certificate.pem`, safe to give out). A certificate from a trusted issuer removes that; it plugs in as another `SealProvider` (`src/seal/mod.rs`).
- **The key** (`storage/seal/key.pem`, on the `seal` volume in production, mounted in the queue worker and the app) lets its holder sign as Paperless. Keep it private. It isn't in the nightly backup; if it's lost, generate another, as `restore.sh` does on a new server. Copies already sealed carry their own certificate and still verify.
- **If it can't seal** (files missing, a key that doesn't match, an expired certificate), no signed copy is made, rather than an unsealed one: the try fails and is retried like any other. A daily check alerts the ops group about that, and from 30 days before the certificate expires.
- **Replacing it:** `seal:generate --replace` deletes the current key and certificate and makes new ones, which the next copy uses without a restart.

### Security headers

Every page carries a Content-Security-Policy with a fresh nonce for its scripts, `Referrer-Policy`, `Permissions-Policy` and `Cross-Origin-Opener-Policy`; the framework adds `X-Frame-Options: SAMEORIGIN` and `nosniff`, and production adds `Strict-Transport-Security` (a year, with subdomains). Traefik sets HSTS and `nosniff` on the storage and websocket hosts.

- `CSP_MODE` (default `report`): `report` sends the policy as `Content-Security-Policy-Report-Only`, so browsers block nothing and report what they would have to `POST /api/csp-reports`. Each kind of violation (directive, what was blocked, which page) is stored once in `csp_violations` and counted, and the ops group is alerted when a new kind appears (at most once an hour); the heartbeat says how many kinds were reported that day. `enforce` makes browsers block it; `off` sends no policy.
- **Switching to enforce:** after a deploy, use the app for a while (sign in, upload, sign a document, open the PDF viewer), check the ops alerts or `SELECT directive, blocked, page, source, occurrences FROM csp_violations ORDER BY last_seen_at DESC;`, fix any, then set `CSP_MODE=enforce` in `infra/production/.env` and `docker compose up -d`.
- **HSTS is hard to undo:** browsers remember it for a year, for every subdomain. Every organization must be served over HTTPS, which the wildcard certificate covers.

### Telegram ops group

Paperless can report to a Telegram group: a daily heartbeat (sent through the queue, so its arrival shows the scheduler, queue worker and database all work) and alerts within five minutes of failed jobs or a stuck queue, at most one an hour per problem. A request that fails with a server error alerts at once, naming the route, the organization and the request id to search the logs for: once an hour per route, and at most five an hour in all. Every message starts with the app name and `APP_ENV`, so one group can serve production and test servers alike. It can't tell you the whole server is down; for that, point an outside check such as UptimeRobot at `https://DOMAIN/up`.

1. Create a bot with [@BotFather](https://t.me/BotFather) (`/newbot`) and keep its token.
2. Create a group, turn on **Topics** in its settings, and add topics such as _Heartbeat_ and _Alerts_.
3. Add the bot to the group as a member that may post.
4. Run `laravel telegram:setup` (`docker compose run --rm app telegram:setup` on the server) and follow it. It checks each step (the bot token, the group, its Heartbeat, Alerts and Billing topics, `.env` and the two features), says exactly what to do for anything missing, such as sending `/start@yourbot` inside each topic (bots in groups only see commands addressed to them), and prints the `.env` lines to paste. Run it again after each step until it says _All set_. It only reads, so it's safe any time.
5. The settings it fills in, in `infra/production/.env` on the server; then apply and check:

```bash
TELEGRAM_BOT_TOKEN=123456:ABC...
TELEGRAM_BOT_USERNAME=paperless_doc_bot   # without the @; for links that open a chat with the bot
TELEGRAM_OPS_CHAT_ID=-1001234567890
TELEGRAM_HEARTBEAT_TOPIC_ID=7
TELEGRAM_ALERTS_TOPIC_ID=8
TELEGRAM_BILLING_TOPIC_ID=9           # new requests and slips to review; the general topic without it
OPS_TIMEZONE=Indian/Maldives      # the heartbeat's clock; the app itself stays in UTC
OPS_HEARTBEAT_HOUR=9
```

```bash
docker compose up -d
docker compose run --rm app feature:enable telegram
docker compose run --rm app feature:enable ops_telegram
docker compose run --rm app ops:test       # sends the heartbeat and a test alert now
```

Two platform-only feature flags, stored in the database and off until enabled, switch it at any time without a deploy or restart: `telegram` is the whole Telegram integration (off means nothing at all is sent), and `ops_telegram` is the heartbeat and alerts (`feature:disable ops_telegram` silences just those). It has nothing to do with organizations: Telegram notifications for their members are switched per organization (`telegram_notifications`), each opting in on its own, including the one that runs the platform; the `telegram` switch can stop them but never opts an organization in. and `feature:list` shows where each flag stands. Without a token, nothing is sent either.

**Staging and production sharing a bot or group.** Every message starts with a line saying where it came from: `🟢 Paperless` from production, `🧪 Paperless` from tests (` · CI` on a runner), 🟡 from anywhere else. Staging also runs with `APP_ENV=production`, so on staging switch on the platform-only `telegram_server_name` feature (`feature:enable telegram_server_name`, or **Features**): its messages are then marked 🟡 and name the server, such as `🟡 Paperless · staging`. The name is the **Server name in Telegram** platform setting (**Platform settings**, or `settings:set telegram_server_name staging`), or the platform domain if that's empty. `setup:fresh:dev` sets it to `testing`; `setup:fresh:prod` leaves it empty. Leave it off on production.

Flags can also be switched per organization, for features rolled out to some organizations first: `feature:enable <name> --tenant <slug>`, and `feature:list --tenant <slug>` shows that organization's flags. Each flag is either app-wide or per organization, and the commands say so if you mix them up. Platform admins can do all of this from **Features** in the platform admin area too, which also shows who switched each flag and when; every switch, from the page or the console, is recorded in `feature_changes`.

### Notification defaults

Where nobody chose, each notification has a default per channel, and every level can change it:

| Notification              | In app | Email | Telegram |
| ------------------------- | ------ | ----- | -------- |
| Your signature is needed  | on     | on    | on       |
| Workflow approved         | on     | off   | off      |
| Workflow rejected         | on     | on    | on       |
| Signed copy ready         | on     | on    | off      |
| A recall needs a decision | on     | on    | on       |
| Your recall was decided   | on     | on    | off      |
| Workflow recalled         | on     | off   | off      |
| Upload failed             | on     | off   | off      |

The inbox gets everything; email is for what needs you or what you'd act on (the "signed copy ready" email follows right after an approval, so approvals aren't emailed); Telegram only for what needs you soon. They're `NotificationType::on_by_default`. `settings:defaults` stores them as the platform's settings; `--force` resets stored ones back to them.

### Telegram notifications for members

Members can get their notifications as messages from the bot, with the same choices as in-app and email. It needs:

1. The bot set up as in [Telegram ops group](#telegram-ops-group), including `TELEGRAM_BOT_USERNAME`, and the platform's `telegram` feature on. The ops group itself isn't needed.
2. The organization opted in: its `telegram_notifications` feature, under **Features** or the Organizations page's **Features** row action (`feature:enable telegram_notifications --tenant <slug>`). Each organization decides for itself, including the one that runs the platform.
3. The member connected Telegram under **Settings → Telegram**: they give their username, open the bot with the button and press **Start**, then enter the 6-digit code the bot sends. Paperless keeps their Telegram user id, chat id and username.

Then Telegram shows as a channel in that organization's notification settings, at every level, and each message names the organization under the usual header (with the server's name where `telegram_server_name` is on). People who haven't connected simply don't have the channel. Starts are found by reading what the bot has seen without marking it handled, so staging and production can share one bot.

### Storage layout and maintenance

Everything of an organization's lives under one prefix in the bucket, `tenants/<organization id>/`, so its usage, export and deletion each read one place: `documents/<file>` for uploads, with `documents/signed/`, `documents/logos/` and `documents/signatures/` beside them, and `quarantine/` for infected files. It's the organization's id rather than its slug, so renaming an organization moves nothing.

Two checks run daily, each telling the ops group when it finds something:

- `storage:audit` compares the bucket with the documents table: files nothing points at, and uploaded documents whose file is gone. Files under an hour old are left out, since signing stores its file just before its row.
- `signing:check` lists approved workflows still without a signed copy. Every try at making one, from the queue, a person's **Retry** or `signing:check --retry`, is kept in `document_workflow_signing_attempts` with its error. Once nothing will try again, the workflow's history gets a "couldn't make the signed copy" entry (the error in its metadata, left out of the signed PDF's own audit trail), the approvals page says it couldn't be made, and the ops group hears which workflow it was. The five-minute health check also alerts on an approved workflow with no copy and no failed try after 15 minutes, which means the queue never picked it up.

### Backups

Everything worth keeping is in two Docker volumes: `paperless-production_postgres-data` (records, audit trails; the database project's) and `paperless-storage_rustfs-data` (every document, signed copy and signature; the storage project's). Each references the other, so back them up together, with the writers stopped for the minute it takes:

```bash
cd infra/production && day=$(date +%F)
docker compose stop app queue scheduler && ./compose.sh storage stop
./compose.sh database exec -T postgres pg_dump -U paperless -Fc paperless > paperless-$day.dump
docker run --rm -v paperless-storage_rustfs-data:/data:ro -v "$PWD":/backup alpine \
    tar czf /backup/rustfs-$day.tar.gz -C /data .
./compose.sh storage start && docker compose start app queue scheduler
```

Copy both files off the server. To restore a pair:

```bash
docker compose stop app queue scheduler reverb && ./compose.sh storage stop
# As migration_user, so the tables are its own and db:grants can set app_user's share (The database).
./compose.sh database exec -T postgres \
    psql -U migration_user -d paperless -c 'DROP SCHEMA public CASCADE' -c 'CREATE SCHEMA public'
./compose.sh database exec -T postgres \
    pg_restore -U migration_user -d paperless --no-owner --no-privileges < paperless-<day>.dump
docker run --rm -v paperless-storage_rustfs-data:/data -v "$PWD":/backup alpine \
    sh -c 'find /data -mindepth 1 -delete && tar xzf /backup/rustfs-<day>.tar.gz -C /data'
(. ./lib.sh && use_migration_user && docker compose run --rm --no-deps -e DATABASE_URL app db:grants)
./compose.sh storage up -d && docker compose up -d
```

A backup is only proven once it has been restored. Rehearse a restore on a scratch server before storing documents you can't lose, then check that an old document still opens and downloads.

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

Tests run on an in-memory SQLite database by default, so each test builds its own. To run them against PostgreSQL instead, set `TEST_DATABASE_URL`. The test runner creates numbered copies of that database (`paperless_test_1`, `paperless_test_2`, …), so the user needs permission to create databases:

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

The CI pipeline also runs formatting, linting, type checking, and automated tests, plus security scanners: `cargo deny` and `npm audit` and Semgrep on every build, and a Trivy scan of the image before it's published. Run the dependency checks locally with:

```bash
cargo install --locked cargo-deny
cargo deny check
npm audit --audit-level=high
```

To accept an advisory that can't be fixed yet, add it to `ignore` in `deny.toml` (or `.trivyignore` for the image) with the reason and the date.

## Project Status

Paperless is built and being readied for a pilot on a shared hosted instance. What's built is described in [`docs/features.md`](docs/features.md); what's next is in [`TODO.md`](TODO.md), with the security and compliance backlog in [`docs/backlog.md`](docs/backlog.md). The designs are in [`docs/workflow-design.md`](docs/workflow-design.md), [`docs/workflow-actions.md`](docs/workflow-actions.md) and [`docs/billing-design.md`](docs/billing-design.md), and the threat model in [`docs/security.md`](docs/security.md). Every change is recorded in [`CHANGELOG.md`](CHANGELOG.md).

## Third-party fonts

Signed copies embed subsets of the fonts in `resources/fonts/`, which are also compiled into the binary (see Signing in [`docs/features.md`](docs/features.md)).

| Font                      | Used for                  | Licence                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| ------------------------- | ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Noto Sans, Noto Sans Mono | Latin, Greek and Cyrillic | SIL Open Font License 1.1 (`resources/fonts/OFL.txt`): embedding and redistribution allowed.                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Faruma 2.0                | Thaana                    | **To check before going live.** Its notice reads "Created by Ibrahim Yasir, Calligraphy by Musthafa Mohamed, Assisted by Ahmed Asif. The President's Office 2002. All rights reserved", with no licence alongside. Its embedding flag (`fsType` 4) allows embedding for viewing and printing, which is how signed copies use it, but that isn't a licence to ship it in the app. Confirm permission with the President's Office, or swap in an openly licensed Thaana font (Noto Sans Thaana, OFL) by changing `FontFile::Thaana` in `src/signing/fonts.rs`. |

## Contributing

Paperless is currently a personal development project. Contributions, suggestions, and discussions are welcome as the project evolves.
