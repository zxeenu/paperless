# Infrastructure

The containers Paperless runs with, on your machine and on the server. Each environment has its own folder; what both share is here.

| Path                                  | What it is                                                                                                   |
| ------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| [`dev/`](dev/README.md)               | Local development: the services `laravel dev` uses on your machine.                                          |
| [`production/`](production/README.md) | The server: the same services, plus the app itself, its queue worker, scheduler, Reverb and nightly backups. |
| `postgres/create-users.sh`            | Makes `migration_user` and `app_user` (below). Postgres runs it on a new volume, in both environments.       |

## The projects

Both environments split the containers into Compose projects by how often they change, so restarting or redeploying one never recreates another. A deploy replaces only the app's containers; the database, the stored files, the scanner and the proxy keep running.

| Project       | Folder         | Services                                                                                                                  | On the server           | Locally                     |
| ------------- | -------------- | ------------------------------------------------------------------------------------------------------------------------- | ----------------------- | --------------------------- |
| `database`    | `database/`    | PostgreSQL                                                                                                                | `paperless-database`    | `paperless-dev-database`    |
| `storage`     | `storage/`     | RustFS (S3-compatible storage)                                                                                            | `paperless-storage`     | `paperless-dev-storage`     |
| `auxiliaries` | `auxiliaries/` | ClamAV, and Mailpit locally                                                                                               | `paperless-auxiliaries` | `paperless-dev-auxiliaries` |
| `proxy`       | `proxy/`       | Traefik, and on the server the read-only Docker API it uses                                                               | `paperless-proxy`       | `paperless-dev-proxy`       |
| `app`         | the folder     | On the server: app, queue, scheduler, Reverb, backup. Locally: only a `migrate` service, as the app runs on your machine. | `paperless-production`  | `paperless-dev`             |

They start in that order, since each one needs those before it. Compose's `depends_on` doesn't reach across projects, so the order is kept by `compose.sh all …` (both environments) and by `deploy.sh` and `restore.sh` on the server.

Locally there's also `backup-storage`, a second RustFS standing in for R2 when rehearsing backups ([`dev/README.md`](dev/README.md#rehearsing-backups-locally)); it isn't part of `all`. Local projects and networks are named `paperless-dev…`, so the production stack can run on the same machine for a rehearsal without either touching the other's.

Each environment has a `compose.sh` that runs `docker compose` on one project, or on all of them in order (stopping in reverse), with the right env file:

```bash
infra/dev/compose.sh all up -d              # on your machine, from the repository root
infra/production/compose.sh storage logs -f # on the server; from infra/production, ./compose.sh
```

### Networks

Projects find each other on two networks, both made outside any one project, so taking a project down never disconnects the others (locally they're `paperless-dev` and `paperless-dev-database`):

- **`paperless`**: everything but the database. Traefik routes to the app, Reverb and RustFS through their labels (production) or `dynamic.yml` (development), RustFS calls the app's upload webhook, and the app reaches ClamAV. `compose.sh` creates it when it's missing; on the server with the subnet `172.30.0.0/24`, which the app trusts as its proxies (`TRUSTED_PROXIES`).
- **`paperless-database`**: the database and whatever logs in to it. The database project creates it (on the server it has no internet access), so start that project first.

### Env files

Every project in an environment reads that environment's one `.env`, except the server's database, which keeps its passwords in `production/database/.env`. Interpolation takes the shell's environment over the file, which is how `restore.sh` turns RustFS's upload notifications off for a while.

## The database users

The app never logs in as the superuser. Three logins, with fixed names; only their passwords come from the env files:

| Login            | Used by                                                                         | Can                                                                                                                                                                                                                                                                    |
| ---------------- | ------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `paperless`      | The users script; locally also tests on Postgres (`TEST_DATABASE_URL`)          | Everything (the superuser).                                                                                                                                                                                                                                            |
| `migration_user` | Migrations, `db:grants`, `db:seed permissions` and restores                     | Owns every table: create, alter, drop, truncate. No limits, so long migrations finish.                                                                                                                                                                                 |
| `app_user`       | The app, queue worker, scheduler, Reverb, nightly dumps and every other command | Read every table. Add, change and delete rows in the rest, but only add to the audit tables and only read `migrations` (`db:grants`). Owns nothing. Its statements time out after 30s, locks after 5s, idle transactions after 60s, and it has at most 50 connections. |

New tables give `app_user` only `SELECT`, through default privileges for whatever `migration_user` creates. `db:grants`, run as `migration_user` after every migration (`deploy.sh`, `restore.sh`, `setup:fresh:dev`, `scripts/migrate.sh`), gives it the rest table by table, then checks every table and fails, naming it, where `app_user`'s privileges differ. A table the superuser created is one it can't fix, so anything that creates tables runs as `migration_user`. The users script is safe to run again: it makes both users if they're missing, sets their passwords and `app_user`'s limits, and hands `migration_user` anything the superuser owns (run `db:grants` after it for those tables). `pg_dump` switches the timeouts off for its own session, so backups aren't cut short.

Where each environment keeps the passwords, and how to set them up, is in [`dev/README.md`](dev/README.md) and [`production/README.md`](production/README.md).

## PostgreSQL's version

Both environments and CI (`.github/workflows/ci.yml`) run `postgres:19.0-alpine`. Every image is pinned to an exact version (the app's base images in the `Dockerfile` too), so a pull never changes what runs: updating one means changing its tag everywhere it appears, `.github/workflows/ci.yml` and `production/backup/Dockerfile` included for Postgres. A new major version can't read the old one's data directory: locally, start a new volume; on a server, dump, start a new volume and restore. The backup image (`production/backup/Dockerfile`) is built from the same Postgres image, since `pg_dump` must be at least the server's version.
