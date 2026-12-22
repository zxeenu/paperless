---

name: testing-frontend
description: How this app tests its frontend — Vitest component and logic tests beside the code (`*.test.tsx`, `renderInApp`, mocking `@/lib/api` and `@inertiajs/react`), and the Playwright end-to-end tests in `e2e/` that run the signing flow against the local app and take the README's and landing page's screenshots. Use when adding or changing a test under resources/js/ or e2e/, when a change to a component the tests cover breaks one, or when retaking screenshots.
---

# Testing the frontend

Two kinds, for two jobs:

| Kind                                      | Where                                           | Runs                                                         | For                                                              |
| ----------------------------------------- | ----------------------------------------------- | ------------------------------------------------------------ | ---------------------------------------------------------------- |
| Component and logic tests (Vitest, jsdom) | beside the code: `resources/js/**/X.test.ts(x)` | `npm test` (CI), `npm run test:watch`                        | what a component or module does: its rules, edge cases, failures |
| End-to-end tests (Playwright)             | `e2e/`                                          | `npm run e2e` against `npm run dev`; CI's End to end job too | the important flows through the real app, and the screenshots    |

The server's behaviour is tested in Rust (`tests/`, see `testing-laravel-rust-apps`). Don't test it again from the frontend, and don't test Mantine, Inertia or React themselves.

## Component and logic tests

- Import from `vite-plus/test` (`describe`, `it`, `expect`, `vi`), never `vitest`. Setup is the `test` block in `vite.config.ts` and `resources/js/test/setup.ts` (jest-dom matchers, cleanup, and stubs for `matchMedia`, `ResizeObserver` and `scrollIntoView`).
- Render components with `renderInApp(ui, { direction })` from `@/test/render`: Mantine with the app's theme, react-query, notifications and English translations, as the app has them. Find things the way people do: `screen.getByRole("button", { name: "Rename" })`, with `@testing-library/user-event` for clicks and typing.
- Mock the edges, not the component: `@/lib/api` (`vi.mock("@/lib/api", () => ({ api: { GET: get } }))`, with `get` from `vi.hoisted`) and `@inertiajs/react`'s `router`. Uploads stub `XMLHttpRequest` (`lib/uploads.test.ts`).
- Module state (`lib/uploads.ts`) is fresh per test with `vi.resetModules()` and a dynamic import. Wrap what updates React outside an event in `act`.
- Write test data in English; the translation check skips test files.
- Pick what's worth it: logic with rules (sanitising, ordering, URLs), components many pages share (`ActionMenu`), and anything a security or data bug would hide in. Check a new test fails when the code it guards is broken.

## End-to-end tests

- `e2e/support/people.ts` has the made-up organization (Kashikeyo Inc.), its people and documents; `e2e/support/app.ts` the helpers: `session(browser, language, person)`, `props(page)` (the current Inertia page's props), `send`/`json` (requests as the signed-in user), `eventually` (for the queue), `word(language, "namespace.key")` with `named()`/`containing()` (labels in either language, past Dhivehi's bidi marks), and `shoot`/`savePdfPage`/`saveFullPage`.
- Projects run in order: `organization.setup.ts` (makes the organization and people, two-factor for the admin, whose session the tests reuse via `officeSession`), then `signing.spec.ts`, then `landing.spec.ts`, which checks the screenshots signing just took.
- Drive the interface for what's being tested and use requests (`json`) only to arrange what isn't (the placement's exact boxes). Assert the outcome from props or what's shown, not only that nothing threw.
- `shoot(page, name, { landing: true })` writes `screenshots/{lang}/`, `docs/images/` (English) and `public/images/{lang}/{light,dark}/`. A new landing screenshot also needs its slide in `Landing.tsx`. `SCREENSHOTS=off` skips saving; `LANGUAGES=en` runs one language.
- Documents can't be deleted, so screenshots meant to be kept are taken in a fresh database; check them by eye before committing.
- CI runs them with `SCREENSHOTS=off` on a fresh stack (`.github/workflows/ci.yml`, End to end): a test that needs something new from the stack (a service, a domain in `/etc/hosts`, a setting) needs it there too.
- Biome's Playwright rules apply to `e2e/**` only (`biome.json` overrides).

## After a change

`npm test`, `npm run check`, and `npm run e2e` when a flow it covers changed (with `npm run dev` running). Record new tests in `CHANGELOG.md` (not `whats-new.md`: people don't see them).
