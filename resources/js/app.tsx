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

import AppLayout from "./layouts/AppLayout";

configureEcho({
    broadcaster: "reverb",
    key: import.meta.env.VITE_REVERB_APP_KEY,
    wsHost: import.meta.env.VITE_REVERB_HOST,
    wsPort: Number(import.meta.env.VITE_REVERB_PORT),
    wssPort: Number(import.meta.env.VITE_REVERB_PORT),
    forceTLS: import.meta.env.VITE_REVERB_SCHEME === "https",
    enabledTransports: ["ws", "wss"],
});

const PagesForNoLayout = ["Login", "ForgotPassword", "ResetPassword", "Error", "Landing"];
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

        const root = createRoot(el);

        root.render(
            <QueryClientProvider client={queryClient}>
                <MantineProvider defaultColorScheme="auto">
                    <ModalsProvider>
                        <Notifications position="top-center" limit={3} />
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
