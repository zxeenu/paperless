# Threat model

What Paperless protects, from whom, where the trust boundaries are, and for each threat the control that handles it today or the roadmap item that will. Keep this file current: when a flow changes, update its section and the diagram in the same change. A control named here is one the code has now; anything still to do links to `TODO.md` or `docs/backlog.md`.

## Contents

- [Assets](#assets)
- [Who might attack](#who-might-attack)
- [Components and trust boundaries](#components-and-trust-boundaries)
- [Data flows](#data-flows)
- [Threats and controls](#threats-and-controls)
- [Accepted risks](#accepted-risks)
- [Gaps found writing this](#gaps-found-writing-this)

## Assets

| Asset                       | Why it matters                                                                            | Where it lives                                                                                                                                |
| --------------------------- | ----------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| Documents and signed copies | The organization's confidential files, and the signed copy is the evidence of an approval | RustFS bucket, keyed by id (`Document::storage_key_for`), SHA-256 in `documents`                                                              |
| Signature images            | Stamped onto signed copies; a stolen one could be pasted elsewhere                        | RustFS under `signatures/`                                                                                                                    |
| The workflow audit trail    | What makes a signed copy trustworthy: who decided, when, after confirming who they were   | `document_workflow_audit_logs`, and the audit-trail pages inside the signed copy                                                              |
| Accounts and sessions       | Whoever holds one acts as that person, including approving                                | `users` (password hash, encrypted two-factor secret and recovery codes), session store                                                        |
| Access grants               | Roles and direct permissions decide everything else                                       | `role_assignments`, `permission_assignments`, `roles`                                                                                         |
| Logs about people           | User logs and impersonation logs show who changed what; they're also personal data        | `user_logs`, `impersonation_logs`                                                                                                             |
| Secrets                     | Any of them opens a boundary                                                              | `.env` on the server: `APP_KEY`, database password, RustFS keys and webhook token, mail credentials, Telegram bot token, Cloudflare DNS token |

## Who might attack

- **An outsider** with no account: guesses passwords, abuses public routes (sign-in, registration, forgotten password, find my organization), sends forged webhooks, or gets hold of a link.
- **A malicious member:** signed in legitimately, tries to see or change what isn't theirs, in their organization or another (tenant isolation), or to approve for someone else.
- **A compromised admin:** an organization admin or platform admin whose account someone else holds. The most powerful accounts, so the ones that need two-factor and leave the most trace.
- **A hostile file:** a PDF or image built to exploit a parser, exhaust memory, or carry malware to the people who download it.
- **A careless operator:** whoever runs the server; leaks a secret, exposes a port, skips a backup, or restores the wrong thing.

## Components and trust boundaries

```mermaid
flowchart LR
    subgraph Internet
        browser([Browser])
        tg([Telegram API])
        mailsrv([Mail provider])
    end

    subgraph Server["Server (Docker network)"]
        traefik[Traefik<br/>TLS, :80 :443]
        app[App<br/>web routes]
        queue[Queue worker]
        sched[Scheduler]
        reverb[Reverb<br/>websockets]
        pg[(Postgres)]
        rustfs[(RustFS<br/>bucket)]
        clamav[ClamAV<br/>clamd]
    end

    browser -- "HTTPS: pages, actions, JSON" --> traefik
    browser -- "WSS ws.domain" --> traefik
    browser -- "HTTPS s3.domain: presigned PUT / GET" --> traefik
    traefik --> app
    traefik --> reverb
    traefik --> rustfs
    rustfs -- "upload webhook, bearer token" --> app
    app --> pg
    queue --> pg
    sched --> pg
    app -- "presign, read" --> rustfs
    queue -- "read, write signed copy" --> rustfs
    app -- "broadcast" --> reverb
    queue -- "INSTREAM scan" --> clamav
    queue -- "broadcast" --> reverb
    queue -- "send" --> mailsrv
    queue -- "send, getUpdates" --> tg
    app -- "getUpdates (linking)" --> tg
```

The boundaries, outermost first:

1. **Browser ↔ Traefik.** Everything from the internet is untrusted. Only Traefik publishes ports (80, 443); TLS from Let's Encrypt through a Cloudflare DNS challenge.
2. **Traefik ↔ app, Reverb, RustFS.** Traefik routes by host: `ws.<domain>` to Reverb, `s3.<domain>` to RustFS, anything else to the app, which decides from the host which organization it's serving (`identify_tenant`) or whether it's the platform (`is_platform_domain`). RustFS's console is published on `127.0.0.1:9001` only, for an SSH tunnel.
3. **App ↔ Postgres, RustFS and ClamAV.** On the private Docker network; Postgres and ClamAV have no published port. The app trusts all three; ClamAV's answers count only for the bytes they were about.
4. **RustFS → app.** The upload webhook comes back in over the private network to `POST /webhooks/rustfs`, accepted only with the shared bearer token (`ensure_rs_webhook_api_key`).
5. **App and worker → Telegram and mail.** Outbound only. Telegram linking reads the bot's updates (`getUpdates`) rather than receiving a webhook, so Telegram never calls in.
6. **Organization ↔ organization.** Not a network boundary but the most important logical one: every organization shares one database and one bucket.

## Data flows

Each flow lists the boundaries it crosses and what checks it there.

- **Sign-in.** `POST /login` checks the password without signing in (throttled per email and IP, per IP, and per email); with two-factor on, the person waits in the session for 10 minutes and finishes at `POST /two-factor-challenge` (code or recovery code, 5 tries a minute and 10 an hour per person, single-use codes). Disabled accounts are refused at both steps. Every signed-in request then passes `Authenticate`, `ensure_user_enabled`, `ensure_two_factor`, `log_impersonation`, `confine_impersonation` and `ensure_tenant_membership` (or `ensure_platform_admin` on the platform).
- **Finding an organization and registering.** Sign-in links (`sign_in_links/store_action.rs`) are throttled per IP and per email and say the same thing whether or not the email exists. Registration (`registration/`) verifies the email with a code, throttled per email, and only while the platform allows registration (`ensure_registration_open`).
- **Password reset.** Throttled per IP; framework reset tokens, 60 minutes, single-use. Resets a platform admin sends are recorded in the user log; organization admins can't send any.
- **Upload.** `upload_start_action` (throttled per person, 20 a minute and 200 an hour) creates the document and returns a 5-minute presigned `PUT` to an id-based key, signed for the declared size and type (`downloads::Links::upload`); the browser sends the file straight to RustFS; RustFS's webhook (or `CheckStaleUploads` if it never comes) runs `uploads::finish`, which copies the file to a new key no upload link was signed for, so it can't be replaced through the link after its checks, and works on the copy: it re-checks the size against the signed size and the platform limit, hashes it, and refuses anything that isn't a parseable, unencrypted PDF; then `ScanUpload` streams it to clamd on the private network, and only a clean answer for the same bytes makes the document usable (infected files go to the organization's `quarantine/`).
- **Viewing and downloading.** Documents, signed copies and saved signatures are served by the app, never as storage links: each request checks tenant ownership and the policy (`DocumentPolicy::download`, or the signature's owner), and is logged. Only files over 25 MB get a 60-second presigned link, with the same headers.
- **Approving.** `decision_action` checks tenant ownership, refuses impersonation (`forbid_impersonation`), locks the workflow (`LockModel`), checks the person is a current participant at the active level, and asks them to confirm who they are (their authenticator code, or their password without two-factor; 5 tries a minute and 10 an hour). Each decision writes an audit entry, with the IP address and browser it came from.
- **Signing.** The queue's `signing::sign` refuses to stamp if the original's SHA-256 no longer matches what the workflow started with, refuses signatories from another organization, stamps the signatures, appends the audit trail, hashes the result and stores it once. A failure retries, then gives up loudly (ops alert, audit entry).
- **Live updates.** Presence channels on Reverb: `users.{user}` for that person only, `tenants.{tenant}.documents` and `.workflows` for the organization's members (`src/routes/channels.rs`), refused to disabled accounts. Only ids go out; pages reload what each viewer may see through the normal routes. Members join under an opaque id, and removing a member or disabling an account closes their open connections at once (`live_updates::disconnect`).
- **Notifications.** Email and Telegram from the queue. Telegram is linked by the person pressing Start on the bot and entering a one-time code the bot sends, matched to the username they gave.
- **Impersonation.** Needs `users.impersonate`; nobody may impersonate someone holding a permission they don't, or a platform admin unless they are one. A platform admin crossing into an organization goes through a single-use handoff link. The session works only in the organization the impersonation was allowed in, live channels included (`confine_impersonation`, `impersonation::reaches`). Every request while impersonating is logged (`log_impersonation`), access-changing actions and approving are refused (`forbid_impersonation`), and anything written records the impersonator (`current_impersonator_id`, user log).

## Threats and controls

Grouped by attacker. **Control** is in the code today; **Gap** points at the work that closes it.

### An outsider

| Threat                                    | Control or gap                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| ----------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Password guessing and credential stuffing | **Control:** 5 a minute per email and IP, 30 in 10 minutes per IP and 20 an hour per email on sign-in (shared with every page that asks for the current password), two-factor required for platform admins and privileged permissions (`two_factor::PRIVILEGED`) and optionally for everyone. **Gap:** anyone can use up an account's 20 tries and keep its owner from signing in meanwhile; new-location alerts (Application security, `docs/backlog.md`). |
| Guessing the two-factor code              | **Control:** 5 tries a minute and 10 an hour per person, each code used once, the challenge expires after 10 minutes, and the person is emailed after 10 wrong codes.                                                                                                                                                                                                                                                                                       |
| Guessing the sign-up code                 | **Control:** 5 tries per code and 30 an hour per email, counted before the code is checked.                                                                                                                                                                                                                                                                                                                                                                 |
| Finding out who has an account            | **Control:** sign-in links and forgotten password answer the same either way.                                                                                                                                                                                                                                                                                                                                                                               |
| Flooding public routes or the mail queue  | **Control:** per-IP and per-email throttles on sign-in links, reset, registration codes. **Gap:** nothing at the edge (Traefik rate limits); see Deployment and operations.                                                                                                                                                                                                                                                                                 |
| Forged upload webhook                     | **Control:** bearer token on a route only reachable inside the network in production; the webhook only names a key, and `uploads::finish` re-reads and checks the file itself. The token is compared in constant time, can be rotated without downtime (`RUSTFS_WEBHOOK_TOKEN_PREVIOUS`), and outside development the app won't start with a weak one.                                                                                                      |
| A leaked presigned link                   | **Control:** documents and signed copies are no longer handed out as storage links: the app checks access on every request and logs it. Upload links last 5 minutes, one object, keys are random ids. Saved signatures too.                                                                                                                                                                                                                                 |
| CSRF                                      | **Control:** the framework's `PreventRequestForgery` on every web route.                                                                                                                                                                                                                                                                                                                                                                                    |
| XSS, clickjacking, downgrade              | **Control:** React and minijinja escape output; a nonce-based Content-Security-Policy, `frame-ancestors 'self'` and `X-Frame-Options`, and HSTS in production (`security_headers`). **Gap:** the policy is report-only until production is clean (Enforce the Content-Security-Policy).                                                                                                                                                                     |
| Reaching internal services                | **Control:** only Traefik publishes ports; Postgres has none; RustFS's console is on localhost; `/docs/api` is off in production (`ensure_not_production`).                                                                                                                                                                                                                                                                                                 |

### A malicious member

| Threat                                                   | Control or gap                                                                                                                                                                                                                                                                                                                                                                            |
| -------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Reading another organization's records                   | **Control:** routes bind tenant-owned models through `EnsureTenantOwnership` (`404`), others filter by `CurrentTenant`; membership is checked on every request; channel auth checks membership.                                                                                                                                                                                           |
| Reading another member's documents in their organization | **Control:** `DocumentPolicy` (owner, shares, folders, `documents.view_any`), checked before every link is made.                                                                                                                                                                                                                                                                          |
| Approving for someone else, or out of turn               | **Control:** only current participants at the active level; identity confirmed at the moment of deciding; `LockModel` and the decision races in `dev:workflow-races`.                                                                                                                                                                                                                     |
| Swapping the document after approvals started            | **Control:** the original's hash is kept when the workflow starts and checked again before signing.                                                                                                                                                                                                                                                                                       |
| Replacing a file after its malware scan                  | **Control:** the checked file is a copy under a key no upload link was signed for (`uploads::finish`).                                                                                                                                                                                                                                                                                    |
| Giving themselves more access                            | **Control:** every grant goes through `UserPolicy::manage_access` or role policies; protected roles; nobody removes the last holder of a protected role; changes are in the user log.                                                                                                                                                                                                     |
| Signing a workflow through alone                         | **Control:** nobody adds themselves as a signatory to a running workflow, and the last signatory a level waits for can only be replaced, never removed, so a level always finishes with someone else's approvals.                                                                                                                                                                         |
| Reading a document by starting a workflow on it          | **Control:** `workflows.start` only covers documents the person may already download.                                                                                                                                                                                                                                                                                                     |
| Impersonating to gain permissions                        | **Control:** refused when the target holds anything the impersonator doesn't (`impersonation_refusal`).                                                                                                                                                                                                                                                                                   |
| Impersonating to reach another organization              | **Control:** the session is tied to the organization it was allowed in and signed out anywhere else (`confine_impersonation`).                                                                                                                                                                                                                                                            |
| Keeping access after removal                             | **Control:** membership is checked on every request, so removal ends it at the next one. **Gap:** an open websocket keeps its subscription until it reconnects (see below).                                                                                                                                                                                                               |
| Messing with names shown to others                       | **Control:** all free text is cleaned before validation (`clean_text_input`, console commands too): no bidi overrides, control or zero-width characters, collapsed whitespace; document names also get `text::clean_pdf_filename`. **Gap:** names in scripts the signed PDF's fonts don't cover (beyond Latin, Greek, Cyrillic and Thaana) print as `?` (More scripts in the signed PDF). |

### A compromised admin

| Threat                                       | Control or gap                                                                                                                                                                                                                                                                                    |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Taking over an admin account                 | **Control:** two-factor required for every privileged permission and every platform admin; nobody in an organization can change or reset another member's account; a reset of a platform admin's two-factor only happens on the server.                                                           |
| Making an invited person's account           | **Control:** the invitation link goes only to the invited address; the inviter never sees it outside local development.                                                                                                                                                                           |
| Adding people who never agreed               | **Control:** joining always takes an accepted invitation, with the account's password if there is one.                                                                                                                                                                                            |
| Quietly granting access or changing accounts | **Control:** the user log records every change with who made it and any impersonator; two-factor changes email the person, and an email change the old address. **Gap:** a password change or reset done by someone else doesn't email them; see Sign-in history and alerts (Identity assurance). |
| Impersonating to approve                     | **Control:** approving is refused while impersonating; every impersonated request is logged. **Gap:** a reason and time limit, and telling the person afterwards (Identity assurance).                                                                                                            |
| Rewriting the audit trail                    | **Control:** no route edits or deletes audit entries, and the signed copy carries its own trail and hash. The app's database user, `app_user`, may only `SELECT` and `INSERT` on audit tables (`db:grants`). **Gap:** the owner, `migration_user`, can still change them (Audit evidence).        |
| Seeing every session, or ending none         | **Gap:** sessions you can see and end, idle and absolute timeouts (Identity assurance).                                                                                                                                                                                                           |

### A hostile file

| Threat                                    | Control or gap                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| A huge file                               | **Control:** every upload link is signed for the size declared when it started (checked against the platform limit for PDFs, 1 MB for signatures and logos), so storage refuses a file of any other size before keeping a byte. When it finishes, the size is checked again: one that differs from the signed size is refused and alerts the ops group (storage isn't checking signatures), and one over a limit lowered since is refused, both deleted from the bucket, before reading it into memory. No body cap on Traefik: the signed size already binds every upload, and a buffering cap would buffer each one.                                                                                                                                                         |
| Not a PDF, or an encrypted one            | **Control:** `Document::pdf_refusal` refuses it, and the document never becomes usable.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| Malware passed on to whoever downloads it | **Control:** ClamAV scans every upload before it's usable (`ScanUpload`), tied to the hash checked on arrival; infected files are quarantined, reported and deleted after the retention period. Signing refuses an original not scanned clean.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Active content run by the reader          | **Control:** `active_content::strip` removes scripts (`/JS`, the `/JavaScript` name tree, `JavaScript` actions, XFA), actions that run on their own (`/AA`, and `/OpenAction` unless it only shows a page), actions that reach outside the document (`Launch`, `SubmitForm`, `ImportData`, `GoToR`, `GoToE`, `Rendition`, `Movie`, `Sound`, `RichMediaExecute`) and attached files (`/EmbeddedFiles`, `/EF`, file attachment annotations), in the sandbox (`sandbox:clean`) when an upload passes its scan, always storing the PDF as written anew from what was read and checked, so nothing only another reader could repair is kept, and again when signing builds the signed copy, which is refused if any is left. Links (`/URI`) stay: readers ask before following one. |
| A parser exploit or decompression bomb    | **Control:** uploads are parsed in a separate process with no environment and limits on memory, CPU time and open files; one that's killed, crashes or times out refuses the file, and images are refused past 4000 pixels on a side before decoding. Signing runs in the same sandbox, so the worker never parses the original or the signature images.                                                                                                                                                                                                                                                                                                                                                                                                                       |
| Served with a dangerous content type      | **Control:** documents and signed copies go out from the app as `application/pdf`, and saved signatures as `image/png`, with `nosniff` and a sandboxing CSP; Traefik adds `nosniff` on the storage host.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |

### A careless operator

| Threat                           | Control or gap                                                                                                                                                            |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A secret leaks                   | **Control:** secrets only in `.env`, required at boot. **Gap:** rotation written down, `*_FILE` secrets (Secrets and cryptography); the Telegram token in logs (below).   |
| A port or bucket left open       | **Control:** the production compose publishes only Traefik. **Gap:** `storage:check` for bucket policy, public access and CORS (Object storage).                          |
| Losing the data                  | **Gap:** encrypted off-server backups and a rehearsed restore (Before a pilot).                                                                                           |
| Wrong time on the server         | **Control:** timestamps come from the server, stored in UTC. **Gap:** NTP and clock authority written down (Audit evidence).                                              |
| A vulnerable dependency or image | **Control:** `cargo deny` (advisories, licences, sources), `npm audit`, Semgrep and a Trivy scan before an image is pushed, all in CI (Operations in `docs/features.md`). |

## Accepted risks

- **Presigned links are bearer tokens.** Anyone with a link can fetch that one file until it expires; the roadmap shortens it rather than removing it.
- **One database and one bucket for every organization.** Isolation is in the application (tenant ownership, policies, membership), tested route by route, not in separate stores.
- **Live updates carry ids only,** and a subscription no longer outlives someone's access: removal and disabling close their connections. If Reverb can't be reached at that moment, the connection is down anyway.
- **Electronic, not digital, signatures.** A signed copy proves an authenticated person's decision through its audit trail and hash, not through a certificate of theirs (Clear electronic-signature limits, Before a pilot). The optional seal is Paperless's own signature on the whole file: whoever takes its key from the queue worker or the app can seal a forged copy, which the recorded hash (`/verify`) would still refuse.

## Gaps found writing this

Added to `TODO.md`:

- **Websocket subscriptions outlive access** (Access control). Channel auth checks membership when someone subscribes, but removing or disabling them doesn't end a subscription already open; and it isn't checked that a disabled account is refused at the broadcasting auth route.
- **The Telegram bot token is in request URLs** (Deployment and operations): `https://api.telegram.org/bot{token}/…`. Fixed for errors, which now say `<bot token>` instead (`telegram::without_token`); the framework's HTTP client still records the full URL in debug-level request logs and tracing spans, so keep `LOG_LEVEL` at `info` or above and don't export spans to a service you wouldn't give the token to.
- **Signature images aren't in the sandbox plan** (Documents and uploads): the sandbox item covers PDFs, but signature images are decoded and stamped too. Fixed: signatures and logos are checked in the sandbox with the PDFs.
