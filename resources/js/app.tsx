import "../css/app.css";

import { createInertiaApp, router } from "@inertiajs/react";
import { MantineProvider } from "@mantine/core";
import { ModalsProvider } from "@mantine/modals";
import { Notifications } from "@mantine/notifications";
import { NavigationProgress } from "@mantine/nprogress";
import { createRoot } from "react-dom/client";

import "@mantine/core/styles.css";
import "@mantine/dates/styles.css";
import "@mantine/notifications/styles.css";
import "@mantine/nprogress/styles.css";
import AppLayout from "./layouts/AppLayout";

void createInertiaApp({
  serverHead: true,
  layout: () => AppLayout,
  progress: {
    color: "#F53003",
  },
  setup({ el, App, props }) {
    if (!el) {
      throw new Error("Element for React SPA mount could not be found!");
    }

    const root = createRoot(el);

    root.render(
      <MantineProvider>
        <ModalsProvider>
          <Notifications />
          <NavigationProgress />
          <App {...props} />
        </ModalsProvider>
      </MantineProvider>,
    );
  },
});

if (import.meta.env.DEV && typeof document !== "undefined") {
  document.addEventListener("laravel:restarted", (event) => {
    event.preventDefault();
    router.reload();
  });
}
