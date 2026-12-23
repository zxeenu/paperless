# Local development infrastructure

The containers Paperless needs on your machine: PostgreSQL, RustFS (storage), ClamAV (malware scanning), Mailpit (email) and Traefik (HTTPS on `*.paperless.localhost`). The app itself runs on your machine with `laravel dev`, not in a container. Commands run from the repository root. How the projects, networks and database users fit together is in [`../README.md`](../README.md); for the server, see [`../production/README.md`](../production/README.md).

## What's here

| Path                            | What it is                                                                                                                                              |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `compose.sh`                    | Runs `docker compose` on one project (`database`, `storage`, `auxiliaries`, `proxy`, `app`) or on `all` in order.                                       |
| `database/`                     | PostgreSQL, on `127.0.0.1:5433`.                                                                                                                        |
| `storage/`                      | RustFS: the API on `127.0.0.1:9002`, the console on `9003`.                                                                                             |
| `auxiliaries/`                  | ClamAV on `127.0.0.1:3310` and Mailpit on `http://localhost:8025`.                                                                                      |
| `proxy/`                        | Traefik on `127.0.0.1:443`. `dynamic.yml` routes to `laravel dev`'s processes and to RustFS; `certs/` holds the certificate `laravel dev:certs` writes. |
| `backup-storage/`               | A second RustFS standing in for R2, for [rehearsing backups](#rehearsing-backups-locally). Not part of `all`.                                           |
| `docker-compose.yml`            | The app's project: only a `migrate` service, behind the `migrate` profile.                                                                              |
| `.env`                          | Every project's settings: the database's three passwords, RustFS's keys, ports. Copied from `.env.example`.                                             |
| `setup-local-database-users.sh` | Points the root `.env` at the two database users and makes them (below).                                                                                |

## The database users

The two users' names are fixed; only their passwords come from `infra/dev/.env`. The superuser and the database are named by `POSTGRES_USER` and `POSTGRES_DB` (`paperless` in the example). From your machine, the host is `localhost` and the port `POSTGRES_PORT` (5433).

| Login            | Password (`infra/dev/.env`) | In the root `.env`                           |
| ---------------- | --------------------------- | -------------------------------------------- |
| `paperless`      | `POSTGRES_PASSWORD`         | `TEST_DATABASE_URL`, if you test on Postgres |
| `migration_user` | `MIGRATION_USER_PASSWORD`   | `MIGRATION_DATABASE_URL`                     |
| `app_user`       | `APP_USER_PASSWORD`         | `DATABASE_URL`                               |

The superuser's password is only needed to create a new volume and for tests on Postgres. If you run tests on SQLite (the default), you can delete it from `infra/dev/.env` once the database is set up, as in production; put it back before `infra/dev/compose.sh all down -v` and starting again, since a new volume needs one.

## Setting up from scratch

1. Copy both env files and give the database's three logins passwords in `infra/dev/.env` (`POSTGRES_PASSWORD`, `MIGRATION_USER_PASSWORD`, `APP_USER_PASSWORD`). Use hex, since they go into URLs: `openssl rand -hex 16`. Or leave the two users' passwords out and step 3 makes them.

    ```bash
    cp .env.example .env
    cp infra/dev/.env.example infra/dev/.env
    ```

2. Make the certificate, before Traefik starts, so it picks it up:

    ```bash
    laravel dev:certs
    ```

3. Point `.env` at the users and start PostgreSQL. Run this before starting the rest: on a new volume Postgres runs the users script on its first start, which fails without the passwords.

    ```bash
    infra/dev/setup-local-database-users.sh
    ```

    It adds the two users' passwords to `infra/dev/.env` if they're missing (keeping any you set), points `.env`'s `DATABASE_URL` at `app_user` and sets `MIGRATION_DATABASE_URL` to `migration_user`, then starts Postgres and runs the users script. It backs both env files up to a temporary folder first, prints no passwords, and is safe to run again.

4. Start the rest and fill the database:

    ```bash
    infra/dev/compose.sh all up -d
    laravel setup:fresh:dev
    ```

    `setup:fresh:dev` migrates and seeds the permissions as `migration_user`, then creates the organizations and accounts as `app_user`. Every account's password is `password`; the main README's [Setting Up](../../README.md#setting-up) lists them.

5. Run the app with `laravel dev` and open `https://paperless.localhost`.

## Starting again

```bash
infra/dev/compose.sh all down -v   # removes the containers and their volumes: the database, stored files and ClamAV's signatures
infra/dev/setup-local-database-users.sh
infra/dev/compose.sh all up -d
laravel setup:fresh:dev
```

Without `-v`, `down` keeps the data. One project at a time works the same way: `infra/dev/compose.sh database down -v` empties only the database. To empty only the database and keep its container: `scripts/migrate.sh migrate:fresh`, then `laravel setup:fresh:dev`.

## Migrating

```bash
scripts/migrate.sh                    # migrate, as migration_user
scripts/migrate.sh migrate:fresh      # any command: migrate:status, db:seed permissions, ...
infra/dev/compose.sh app --profile migrate run --rm --build migrate   # from the production image
```

`scripts/migrate.sh` runs the command with `MIGRATION_DATABASE_URL` from `.env`, and after a `migrate` command runs `db:grants`, which gives `app_user` its share of new tables (only `SELECT` until then). The `migrate` service builds the production image (a release build, so slow the first time) and migrates as `migration_user` on the database's network, the way production does; pass a command after `migrate` to run something else, such as `migrate:status`, and run `db:grants` with it after migrating.

`laravel migrate` on its own runs as `app_user`, which can't create tables, so it fails with "permission denied for schema public".

## Rehearsing backups locally

The production stack's `backup` container writes an encrypted restic repository to R2. To rehearse a backup and a restore without the real bucket, `backup-storage/` runs a second RustFS, with its own keys and volume, as the repository's bucket:

1. Set `BACKUP_STORAGE_SECRET_KEY` in `infra/dev/.env` (see `.env.example`; at least 8 characters), then start it:

    ```bash
    infra/dev/compose.sh backup-storage up -d
    ```

2. Open its console at `http://localhost:9004`, sign in with `BACKUP_STORAGE_ACCESS_KEY` and `BACKUP_STORAGE_SECRET_KEY`, and create the bucket `paperless-backups`.
3. In the production stack's `infra/production/.env`, point the backups at it:

    ```bash
    BACKUP_REPOSITORY=s3:http://host.docker.internal:9000/paperless-backups
    BACKUP_ACCESS_KEY_ID=<BACKUP_STORAGE_ACCESS_KEY>
    BACKUP_SECRET_ACCESS_KEY=<BACKUP_STORAGE_SECRET_KEY>
    ```

    Containers reach it as `host.docker.internal`. Docker Desktop provides that name; with Docker Engine on Linux, give `backup` `extra_hosts: ["host.docker.internal:host-gateway"]` in an override file, and set `BACKUP_STORAGE_HOST` to the bridge's address (`ip -4 addr show docker0`, usually `172.17.0.1`), since the port is published there instead of on `127.0.0.1`.

4. Back up, then restore, from `infra/production`: `docker compose exec backup backup`, then `REHEARSAL=1 ./restore.sh <tag>`.

Its data lives in the `paperless-dev_backup-storage-data` volume; `infra/dev/compose.sh backup-storage down -v` deletes it.

## Day to day

```bash
infra/dev/compose.sh all ps                    # what's running
infra/dev/compose.sh storage restart           # one project, leaving the others running
infra/dev/compose.sh database logs -f          # or storage, auxiliaries, proxy
infra/dev/compose.sh database exec postgres psql -U app_user paperless         # what the app sees
infra/dev/compose.sh database exec postgres psql -U migration_user paperless   # to change tables by hand
```

Inside the container `psql` asks for no password. After changing a password in `infra/dev/.env`, run `infra/dev/setup-local-database-users.sh` again, which updates `.env` and the users to match.

The main README's [Local URLs](../../README.md#local-urls) lists every address, and its Troubleshooting covers certificate warnings, `502`s and storage that can't be reached.
