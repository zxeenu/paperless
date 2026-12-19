---

name: inertia-frontend
description: Builds Inertia v3, React, TypeScript, and Tailwind frontend pages and forms in a Laravel for Rust application. Use when creating or editing files under resources/js/, resources/css/, resources/views/, or wiring Inertia responses and shared props.
---

# Inertia Frontend (React + TypeScript + Vite Plus)

Consult `<docs>/inertia.md` (via `.agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh`) for Laravel for Rust's server-side Inertia integration (rendering, deferred/live props, flash data, error pages, SSR, and testing). For client-side Inertia v3 APIs (`@inertiajs/react`, `<Form>`, `useForm`, persistent layouts, manual visits, scroll management), you can also consult the official Inertia docs at https://inertiajs.com/docs/v3—just note that server-side examples there are written in Laravel PHP, so always check the installed `<docs>/inertia.md` for the Rust API.

## Layout

- `resources/js/app.tsx` — Inertia client entry point.
- `resources/js/pages/` — Page components matching `inertia::render("Posts/Index", ...)` → `resources/js/pages/Posts/Index.tsx`.
- `resources/js/pages/Error.tsx` — Custom Inertia error page.
- `resources/views/app.html` — Root HTML template.
- `resources/css/app.css` — Tailwind CSS v4 entry point.
- `src/http/middleware/handle_inertia_requests.rs` — Shared props, root view, error page, and asset versioning.

Put reusable components in `resources/js/components/`, layouts in `resources/js/layouts/`, and shared types in `resources/js/types/`. Keep types used by only one page in the page file.

## Backend-to-Frontend Conventions

- Render pages from `web` routes using `inertia::render("Resource/Page", props! { ... })`. Inertia routes must run `HandleInertiaRequests` (registered on the `web` middleware group in `src/app.rs`).
- Pass only the props the page needs—avoid dumping sensitive columns (like password hashes or tokens) into serialized props.
- Use `HandleInertiaRequests::share` for shared props, such as an authenticated user summary or the app name.
- For a one-time message after a form submission, call `inertia::flash` before returning the redirect. Read the message from `usePage().flash` and check its type before rendering it, for example with `typeof toast === 'string'`.
- The starter's `props.status` comes from session flash, such as a notice set with `Redirect::with` before Inertia middleware runs. See `inertia.md#expired-pages` in the installed docs for that pattern.
- Return `redirect!(...)` or `Redirect::to(...)` after `POST`/`PUT`/`PATCH`/`DELETE` handlers so Inertia follows the redirect cleanly. Validation errors automatically redirect back with errors attached to the form.

## React, Inertia v3 & Tailwind v4 Conventions

- Type every page component's props explicitly to match the Rust `props! { ... }` payload.
- Build every link, `router` visit and form URL with `url` from `@/lib/url`, which takes what `api` takes and is typed from the same `api.d.ts`: `url.GET("/folders/{folder}", { params: { path: { folder: folder.id } } })`, `router.delete(url.DELETE("/groups/{group}", { params: { path: { group: group.id } } }))`, `url.GET("/workflows", { params: { query: { status: "pending" } } })`. A route, method or parameter that doesn't exist is a type error, so links follow the server through `npm run types:api`. Never write a path by hand.
- Always use Inertia's `<Link>` component (not `<a>` tags) for internal links so navigation stays client-side.
- Prefer Inertia's `<Form>` component from `@inertiajs/react` for form submissions (it handles CSRF, validation errors, `processing`, and resets cleanly). Use `useForm` only when you need programmatic control, and never submit raw `<form>` elements without Inertia.
- Always handle the initial `undefined` state with a loading or skeleton state when rendering deferred props.
- Configure Tailwind CSS v4 theme tokens in `resources/css/app.css` with `@import "tailwindcss";` and `@theme` (do not create a `tailwind.config.js`). Avoid deprecated v3 utilities (`bg-opacity-*` → `bg-blue-500/50`, `flex-shrink-*` → `shrink-*`, `flex-grow-*` → `grow-*`), prefer `gap-*` over margins for spacing between siblings, and match existing `dark:` variants if the app supports dark mode.
- If SSR is enabled, keep initial server and client renders identical—pass timestamps, locale, or random values from Rust props, or initialize browser-only state inside `useEffect`.
- If frontend changes aren't appearing or you hit a Vite manifest error, run `npm run build` (or ensure `npm run dev` is running).

## Interface text (translations)

Every word people read lives in `resources/js/i18n/en/<namespace>.json`, never in a component. English is the source and the fallback, so a key missing from another language shows in English.

- One namespace per area (`layout`, `documents`, `folders`…); text used across areas, such as Cancel, goes in `common`. A new namespace is imported and added to `resources` in `resources/js/i18n/index.ts`.
- In components, `const { t } = useTranslation("folders")` and `t("share.title")`. Outside React (a helper that shows a notification), `import i18n from "@/i18n"` and `i18n.t(...)`. Keys are typed against the English files, so a missing or misspelled key, or a missing value, fails `npm run types:check`.
- Values go through interpolation (`"acting": "Impersonating {{name}}"`, `t("impersonation.acting", { name })`), never by joining translated pieces, since word order differs between languages. Counts use plurals (`"documents_one"`, `"documents_other"`, `t("documents", { count })`).
- Text with a link or emphasis inside it is one string with tags, rendered with `<Trans t={t} i18nKey="…" components={{ settings: <Anchor … /> }} />`.
- Keys name what the text is for (`share.title`, `bell.markAllRead`), not its words. Fields that hold a key rather than text are named for it (`labelKey`), so they aren't mistaken for text.
- Other languages live beside English (`resources/js/i18n/dv/`) with the same files and keys; a key they lack falls back to English. The check fails on a key English doesn't have, or a string whose `{{values}}` or tags differ from English's. Dhivehi is offered only in local development for now (`canPreviewDhivehi`); it's right to left, so use Mantine's logical spacing and props (`ms`/`me`, `ps`/`pe`, `justify="flex-end"`) rather than left and right.
- Text the server sends (flash messages, validation errors, notification titles, page titles from props) is shown as it comes; it's translated on the server's side separately.
- `npm run i18n:check` (part of `npm run check`, so CI) fails on words written into components: between tags, in text props (`label`, `title`, `placeholder`, `aria-label`…) and object keys of the same names, and in literals that read like a sentence. Names that never change, such as Paperless and Telegram, are allowed in `scripts/check-i18n.mjs`; anything else that must stay (a version number) gets `// i18n-ignore` with the reason on the line before.

## Verification Commands

```sh
npm run types:check   # TypeScript typecheck (tsc --noEmit)
npm run check         # Biome lint/format, the typecheck and the translation check
npm run build         # Production frontend build
npm run build:ssr     # Production client + SSR build
```
