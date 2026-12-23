---

name: writing-pages
description: How this app adds an Inertia page, end to end — the `_page` handler and its props, the React component under resources/js/pages/, the layout it renders in, and how it's tested. Covers the two kinds — a signed-in page inside the app's sidebar layout, and a public page (sign-in, password reset, and the like) that's listed in `PagesForNoLayout` in resources/js/app.tsx. Use when creating or renaming a page, or making a page public.
---

# Writing pages

A page is two halves with one name: a `_page` handler that calls `inertia::render("Name", props)`, and `resources/js/pages/Name.tsx`. The name is the file's path under `pages/` without `.tsx` (`"Users/Access"` is `pages/Users/Access.tsx`).

Which layout a page gets is decided in `resources/js/app.tsx`. Pages listed in `PagesForNoLayout` get no sidebar (`PublicLayout`, which only adds the platform's banner), and the ones also in `WithoutBanner` get no banner either.

Every other page renders inside `AppLayout`: the header, the sidebar and the notification bell, all of which assume someone is signed in. So:

- **Signed-in page:** nothing to do in `app.tsx`.
- **Public page:** add its name to `PagesForNoLayout`. Forgetting it renders the page inside the sidebar layout, for someone who isn't signed in. Nothing fails, so check this every time.

Handler conventions (file naming, the route macro, authorization) are in the `writing-handlers` skill; this skill covers what's particular to pages.

## A signed-in page

### 1. The handler

`src/http/handlers/<resource>/<name>_page.rs`, in the `Web` group (members of the organization at that domain) or `Platform` (platform admins on the platform domain). The group's middleware signs people in and checks membership, so the handler only authorizes:

```rust
use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::{GroupPolicy, User};

#[derive(Serialize, schemars::JsonSchema)]
pub struct GroupsPageProps {
    pub title: String,
    pub groups: Vec<GroupRow>,
}

/// The organization's groups, for managing who's in them.
#[get(path = "/groups", group = Web, props = GroupsPageProps)]
pub async fn handler(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(GroupPolicy::manage, ()).await?;

    Ok(inertia::render(
        "Groups/Index",
        GroupsPageProps {
            title: "Groups".to_string(),
            groups: /* … */,
        },
    ))
}
```

- `props = …PageProps` is required: it's what the frontend's types are generated from. Every struct in the props derives `schemars::JsonSchema`.
- Props carry only what the page shows, with timestamps as `String`s. Give the page a `title`.
- Declare the module (`pub mod groups_page;`) in its `mod.rs`; the route macro registers the route.

### 2. The types

```shell
cargo build && npm run types:api
```

This regenerates `resources/js/types/api.d.ts`, where the props appear as `components["schemas"]["GroupsPageProps"]`. Run it again whenever the props change.

### 3. The component

`resources/js/pages/Groups/Index.tsx`. Signed-in pages are a `Stack gap="lg"` that starts with a `PageHeader`:

```tsx
import { Stack } from "@mantine/core";
import PageHeader from "@/components/PageHeader";
import { useTranslation } from "react-i18next";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["GroupsPageProps"];

export default function GroupsIndex({ title, groups }: PageProps) {
    const { t } = useTranslation("groups");

    return (
        <Stack gap="lg">
            <PageHeader title={title} description={t("index.description")} />

            {/* … */}
        </Stack>
    );
}
```

- Type props with the generated schema; never write the shape by hand.
- Data every page has (the user, the organization, permissions such as `can_manage_groups`, the flashed `status`) comes from `useSharedPageProps()` (`@/hooks/use-shared-page-props`), not from the page's props.
- Internal links use Inertia's `Link`; forms use `useForm` or `<Form>`; actions flash a `message` that `AppLayout` shows.
- Every word on the page comes from the translation files: add a namespace for the area, or use its existing one, and read it with `useTranslation` (see "Interface text" in `inertia-frontend`). `npm run check` fails on text written into the component.

### 4. The sidebar

If people should find the page from the sidebar, add a `NavigationItem` in `resources/js/layouts/AppLayout.tsx` (`navigation`, `organizationNavigation` or `platformNavigation`), shown only to those allowed to open it, using the matching `can_…` flag from `useNavigation()` (`GET /navigation`, `src/http/handlers/navigation/navigation_query.rs`; add the flag there if it's new).

## A public page

For people who aren't signed in: sign-in, password reset, finding where to sign in.

### 1. The handler

Still in the `Web` group, but without the group's sign-in and membership checks, and with `RedirectIfAuthenticated` when only guests need it (someone signed in is sent to their home page):

```rust
use laravel::inertia::{self, Page};
use route_macros::get;

use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;

/// Asks for an email address to send a password reset link to.
#[get(
    path = "/forgot-password",
    group = Web,
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = ForgotPasswordPageProps
)]
pub async fn handler(request: Request) -> laravel::Result<Page> { /* … */ }
```

- Nobody is signed in, so there's no `Authenticated<User>` and no policy. Reveal nothing about who has an account: an action that takes an email gives the same answer either way, and is rate limited (see `forgot_password_action.rs`).
- Public pages still serve every domain. If the page belongs to one kind of domain only, such as the platform's, check `request.host()` and redirect elsewhere (see `sign_in_links/create_page.rs`).
- A page with no props of its own renders `serde_json::json!({})` and leaves out `props = …`.

### 2. `PagesForNoLayout`

Add the page's name to `PagesForNoLayout` in `resources/js/app.tsx`. Signing up and the public PDF check on the platform's domain aren't pages of their own: their routes render `Landing` with a prop saying what's open over it (`Shutters`).

### 3. The component

With no layout, the page brings its own frame. Follow `ForgotPassword.tsx` or `FindOrganization.tsx`: a back link top-left, `ColorSchemeToggle` top-right, and a narrow centred column:

```tsx
import { Link, useForm } from "@inertiajs/react";
import { Box, Button, Container, Paper, Stack, Text, Title } from "@mantine/core";
import { IconArrowLeft } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import ColorSchemeToggle from "@/components/ColorSchemeToggle";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { url } from "@/lib/url";

export default function FindOrganization() {
    const { t } = useTranslation("public");
    const { status } = useSharedPageProps();

    return (
        <>
            <Box pos="absolute" top="var(--mantine-spacing-md)" left="var(--mantine-spacing-md)">
                <Button
                    component={Link}
                    href={url.GET("/login")}
                    variant="subtle"
                    color="gray"
                    size="sm"
                    leftSection={<IconArrowLeft size={16} />}
                >
                    {t("findOrganization.signIn")}
                </Button>
            </Box>

            <Box pos="absolute" top="var(--mantine-spacing-md)" right="var(--mantine-spacing-md)">
                <ColorSchemeToggle />
            </Box>

            <Container size={420} my="xl">
                <Stack gap="lg">
                    <Stack align="center" gap="xs">
                        <Title order={2}>{t("findOrganization.findWhereToSign")}</Title>
                        <Text c="dimmed" size="sm" ta="center">
                            …
                        </Text>
                    </Stack>

                    <Paper withBorder shadow="sm" radius="md" p="xl">
                        {/* the form */}
                    </Paper>
                </Stack>
            </Container>
        </>
    );
}
```

- The shared props have no user here: `user_id` is empty, and `useNavigation()` has nothing to load. Read the flashed `status` from `useSharedPageProps()`.
- Link to the page from wherever people need it, usually the sign-in page (`Login.tsx`), guarded by a prop the handler sets when it applies.

## Testing a page

In `tests/`, request it on the right host and check the component and props:

```rust
app.get("/groups")
    .header("Host", &tenant.domain)
    .acting_as(&manager)
    .await
    .assert_ok()
    .assert_inertia()
    .component("Groups/Index")
    .equals("title", "Groups");
```

- A signed-in page: also test someone without the permission gets `assert_forbidden()`, and a guest is redirected to `/login`.
- A public page: test it renders without `acting_as`, on the domains it's for, and redirects on the others.
- The tests can't see the layout; `PagesForNoLayout` is checked by looking at the page in a browser.

## Before you're done

```shell
cargo clippy --all-targets
cargo test
npm run types:api
npx biome check --write resources/js
npm run types:check
npm run build
```
