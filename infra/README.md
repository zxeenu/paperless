# Local development infrastructure

The containers Paperless needs on your machine: PostgreSQL, RustFS (storage), ClamAV (malware scanning), Mailpit (email) and Traefik (HTTPS on `*.paperless.localhost`). The app itself runs on your machine with `laravel dev`, not in a container. Commands run from the repository root. For the server, see [`production/README.md`](production/README.md).

## What's here

| Path                             | What it is                                                                                              |
| -------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `docker-compose.yml`             | The containers above, plus a `migrate` service behind the `migrate` profile.                            |
| `.env`                           | Their settings: the database's three passwords, RustFS's keys, ports. Copied from `.env.example`.       |
| `setup-local-database-users.sh`  | Points the root `.env` at the two database users and makes them (below).                                |
| `postgres/create-users.sh`       | Makes `migration_user` and `app_user`. Postgres runs it on a new volume; production runs it too.       |
| `traefik/dynamic.yml`            | Traefik's routes to `laravel dev`'s processes and to RustFS.                                            |
| `certs/`                         | The certificate `laravel dev:certs` writes for `paperless.localhost` and its subdomains.               |
| `production/`                    | The server's setup. Not used locally.                                                                   |

## The database users

As in production, the app never logs in as the superuser:

The two users' names are fixed; only their passwords come from `infra/.env`. The superuser and the database are named by `POSTGRES_USER` and `POSTGRES_DB` (`paperless` in the example). From your machine, the host is `localhost` and the port `POSTGRES_PORT` (5433).

| Login            | Password (`infra/.env`)   | Used by                                                         | Can                                                                                    |
| ---------------- | ------------------------- | --------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| `paperless`      | `POSTGRES_PASSWORD`       | The users script, and tests on Postgres (`TEST_DATABASE_URL`)   | Everything (the superuser).                                                            |
| `migration_user` | `MIGRATION_USER_PASSWORD` | Migrations and `db:seed permissions` (`MIGRATION_DATABASE_URL`) | Owns every table: create, alter, drop, truncate, triggers.                             |
| `app_user`       | `APP_USER_PASSWORD`       | The app, `laravel dev` and every other command (`DATABASE_URL`) | Read, add, change and delete rows in every table, including future ones. Owns nothing. |

The superuser's password is only needed to create a new volume and for tests on Postgres. If you run tests on SQLite (the default), you can delete it from `infra/.env` once the database is set up, as in production; put it back before `docker compose down -v` and starting again, since a new volume needs one.

`app_user` gets new tables through default privileges for whatever `migration_user` creates. So migrate as `migration_user`, never the superuser: a table the superuser creates leaves the app with "permission denied" on it until the users script runs again.

## Setting up from scratch

1. Copy both env files and give the database's three logins passwords in `infra/.env` (`POSTGRES_PASSWORD`, `MIGRATION_USER_PASSWORD`, `APP_USER_PASSWORD`). Use hex, since they go into URLs: `openssl rand -hex 16`. Or leave the two users' passwords out and the next step makes them.

    ```bash
    cp .env.example .env
    cp infra/.env.example infra/.env
    ```

2. Make the certificate, before Traefik starts, so it picks it up:

    ```bash
    laravel dev:certs
    ```

3. Point `.env` at the users and start PostgreSQL. Run this before any `docker compose up`: on a new volume Postgres runs the users script on its first start, which fails without the passwords.

    ```bash
    infra/setup-local-database-users.sh
    ```

    It adds the two users' passwords to `infra/.env` if they're missing (keeping any you set), points `.env`'s `DATABASE_URL` at `app_user` and sets `MIGRATION_DATABASE_URL` to `migration_user`, then starts Postgres and runs the users script. It backs both env files up to a temporary folder first, prints no passwords, and is safe to run again.

4. Start the rest and fill the database:

    ```bash
    docker compose -f infra/docker-compose.yml up -d
    laravel setup:fresh:dev
    ```

    `setup:fresh:dev` migrates and seeds the permissions as `migration_user`, then creates the organizations and accounts as `app_user`. Every account's password is `password`; the main README's [Setting Up](../README.md#setting-up) lists them.

5. Run the app with `laravel dev` and open `https://paperless.localhost`.

## Starting again

```bash
docker compose -f infra/docker-compose.yml down -v   # removes the containers and their volumes: the database and stored files
infra/setup-local-database-users.sh
docker compose -f infra/docker-compose.yml up -d
laravel setup:fresh:dev
```

Without `-v`, `down` keeps the data. To empty only the database and keep the containers: `scripts/migrate.sh migrate:fresh`, then `laravel setup:fresh:dev`.

## Migrating

```bash
scripts/migrate.sh                    # migrate, as migration_user
scripts/migrate.sh migrate:fresh      # any command: migrate:status, db:seed permissions, ...
docker compose -f infra/docker-compose.yml --profile migrate run --rm --build migrate   # from the production image
```

`scripts/migrate.sh` runs the command with `MIGRATION_DATABASE_URL` from `.env`. The `migrate` service builds the production image (a release build, so slow the first time) and migrates as `migration_user` on the Compose network, the way production does; pass a command after `migrate` to run something else, such as `migrate:status`.

`laravel migrate` on its own runs as `app_user`, which can't create tables, so it fails with "permission denied for schema public".

## Day to day

```bash
docker compose -f infra/docker-compose.yml ps                 # what's running
docker compose -f infra/docker-compose.yml logs -f postgres   # or rustfs, clamav, mailpit, traefik
docker compose -f infra/docker-compose.yml exec postgres psql -U app_user paperless         # what the app sees
docker compose -f infra/docker-compose.yml exec postgres psql -U migration_user paperless   # to change tables by hand
```

Inside the container `psql` asks for no password. After changing a password in `infra/.env`, run `infra/setup-local-database-users.sh` again, which updates `.env` and the users to match.

The main README's [Local URLs](../README.md#local-urls) lists every address, and its Troubleshooting covers certificate warnings, `502`s and storage that can't be reached.
