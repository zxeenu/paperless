import "../css/app.css";

import { createInertiaApp, router } from "@inertiajs/react";
import { configureEcho } from "@laravel/echo-react";
import {
    Badge,
    createTheme,
    DirectionProvider,
    MantineProvider,
    mergeThemeOverrides,
} from "@mantine/core";
import { ModalsProvider } from "@mantine/modals";
import { Notifications } from "@mantine/notifications";
import { NavigationProgress } from "@mantine/nprogress";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createRoot } from "react-dom/client";

import "@mantine/core/styles.css";
import "@mantine/code-highlight/styles.css";
import "@mantine/dates/styles.css";
import "@mantine/notifications/styles.css";
import "@mantine/nprogress/styles.css";
import "@mantine/schedule/styles.css";
import "@mantine/spotlight/styles.css";
// Served with the app, so no page asks a font host for them.
import "@fontsource/instrument-sans/400.css";
import "@fontsource/instrument-sans/500.css";
import "@fontsource/instrument-sans/600.css";
import "@fontsource/instrument-sans/700.css";

import { theme as baseTheme, cssVariablesResolver } from "@/theme";
import type { components } from "@/types/api";
import { PublicLayout } from "./components/PlatformBanner";
import { direction, language, languageFor } from "./i18n";
import AppLayout from "./layouts/AppLayout";

type SharedPageProps = components["schemas"]["SharedPageProps"];

const PagesForNoLayout = [
    "Login",
    "ForgotPassword",
    "ResetPassword",
    "AcceptInvitation",
    "Error",
    "Landing",
    "FindOrganization",
    "TwoFactorChallenge",
    "TwoFactorRequired",
    "Verify",
];
// The marketing pages (the landing page, and the public PDF check in its style) don't show the
// platform's banner; every other page does.
const WithoutBanner = ["Landing", "Verify"];
const queryClient = new QueryClient();
// Faseyha first, so Thaana has its own face and Latin text falls through to the usual one. Taller
// lines, so the marks above and below the letters aren't cut off where a box clips its content.
const THAANA_LINE_HEIGHT = "1.8";
const THAANA_HEADING_LINE_HEIGHT = "1.6";
// Badges draw Thaana from a larger face ("Faseyha Badge", see i18n/index.ts) to match their Latin
// capitals, and get four pixels more height, so the marks above and below the letters have room.
const THAANA_BADGE_FONT =
    '"Faseyha Badge", "Instrument Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
const THAANA_BADGE_HEIGHTS: Record<string, string> = {
    xs: "1.25rem",
    sm: "1.375rem",
    md: "1.5rem",
    lg: "1.875rem",
    xl: "2.25rem",
};
const THAANA_FONT =
    'Faseyha, "Instrument Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
// A step up for the small headings, whose Thaana grows less than the text under them: a section's
// h5 otherwise came out the size of its entries. Each stays below the level above it.
const THAANA_SMALL_HEADINGS: Record<string, string> = {
    h3: "1.5rem",
    h4: "1.375rem",
    h5: "1.25rem",
    h6: "1.0625rem",
};
const THAANA_HEADING_FONT =
    '"Faseyha Heading", "Instrument Sans", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
const theme =
    language === "dv"
        ? mergeThemeOverrides(
              baseTheme,
              createTheme({
                  fontFamily: THAANA_FONT,
                  lineHeights: Object.fromEntries(
                      ["xs", "sm", "md", "lg", "xl"].map((size) => [size, THAANA_LINE_HEIGHT]),
                  ),
                  headings: {
                      fontFamily: THAANA_HEADING_FONT,
                      sizes: Object.fromEntries(
                          ["h1", "h2", "h3", "h4", "h5", "h6"].map((heading) => [
                              heading,
                              {
                                  lineHeight: THAANA_HEADING_LINE_HEIGHT,
                                  ...(THAANA_SMALL_HEADINGS[heading] && {
                                      fontSize: THAANA_SMALL_HEADINGS[heading],
                                  }),
                              },
                          ]),
                      ),
                  },
                  components: {
                      Badge: Badge.extend({
                          styles: { root: { fontFamily: THAANA_BADGE_FONT } },
                          vars: (_theme, props) => {
                              const height =
                                  THAANA_BADGE_HEIGHTS[
                                      typeof props.size === "string" ? props.size : "md"
                                  ];
                              return { root: height ? { "--badge-height": height } : {} };
                          },
                      }),
                  },
              }),
          )
        : baseTheme;

// Text is translated as each module loads, so a visit to a page in another language, such as from an
// organization's page to the platform's, loads it afresh.
router.on("before", (event) => {
    const { method, url, prefetch } = event.detail.visit;
    if (method === "get" && !prefetch && languageFor(url.pathname) !== language) {
        event.preventDefault();
        window.location.href = url.href;
    }
});

void createInertiaApp({
    serverHead: true,
    layout: (page) =>
        WithoutBanner.includes(page)
            ? undefined
            : PagesForNoLayout.includes(page)
              ? PublicLayout
              : AppLayout,
    progress: {
        color: "#5b8a4e",
    },
    setup({ el, App, props }) {
        if (!el) {
            // i18n-ignore: for developers, before any interface exists
            throw new Error("Element for React SPA mount could not be found!");
        }

        // The server says where Reverb is, so the same build works on any domain.
        const shared = props.initialPage.props as unknown as SharedPageProps;
        configureEcho({
            broadcaster: "reverb",
            key: shared.reverb_key,
            wsHost: shared.reverb_host,
            wsPort: shared.reverb_port,
            wssPort: shared.reverb_port,
            forceTLS: shared.reverb_scheme === "https",
            enabledTransports: ["ws", "wss"],
        });

        const root = createRoot(el);

        root.render(
            <QueryClientProvider client={queryClient}>
                <DirectionProvider initialDirection={direction} detectDirection={false}>
                    <MantineProvider
                        defaultColorScheme="auto"
                        theme={theme}
                        cssVariablesResolver={cssVariablesResolver}
                    >
                        <ModalsProvider>
                            {/* At the start of the reading direction: bottom left, or bottom right in Dhivehi. */}
                            <Notifications
                                position={direction === "rtl" ? "bottom-right" : "bottom-left"}
                                limit={3}
                            />
                            <NavigationProgress />
                            <App {...props} />
                        </ModalsProvider>
                    </MantineProvider>
                </DirectionProvider>
            </QueryClientProvider>,
        );
    },
});

if (import.meta.env.DEV && typeof document !== "undefined") {
    document.addEventListener("laravel:restarted", (event) => {
        event.preventDefault();
        router.reload();
    });
}
