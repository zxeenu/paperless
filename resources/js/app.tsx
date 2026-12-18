import "../css/app.css";

import { createInertiaApp, router } from "@inertiajs/react";
import { configureEcho } from "@laravel/echo-react";
import { MantineProvider } from "@mantine/core";
import { ModalsProvider } from "@mantine/modals";
import { Notifications } from "@mantine/notifications";
import { NavigationProgress } from "@mantine/nprogress";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createRoot } from "react-dom/client";

import "@mantine/core/styles.css";
import "@mantine/dates/styles.css";
import "@mantine/notifications/styles.css";
import "@mantine/nprogress/styles.css";

import "./i18n";

import type { components } from "@/types/api";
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
];
// Sign-up pages bring their own layout.
const isWithoutLayout = (page: string) =>
    PagesForNoLayout.includes(page) || page.startsWith("Registration/");
const queryClient = new QueryClient();

void createInertiaApp({
    serverHead: true,
    layout: (page) => (isWithoutLayout(page) ? undefined : AppLayout),
    progress: {
        color: "#F53003",
    },
    setup({ el, App, props }) {
        if (!el) {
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
                <MantineProvider defaultColorScheme="auto">
                    <ModalsProvider>
                        <Notifications position="bottom-left" limit={3} />
                        <NavigationProgress />
                        <App {...props} />
                    </ModalsProvider>
                </MantineProvider>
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
