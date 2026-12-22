import { DirectionProvider, MantineProvider } from "@mantine/core";
import { Notifications } from "@mantine/notifications";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render } from "@testing-library/react";
import type { ReactElement } from "react";
import "@/i18n";
import { cssVariablesResolver, theme } from "@/theme";

/**
 * Renders `ui` inside the providers the app gives every page (`app.tsx`), with a fresh query
 * cache that doesn't retry, so a failed request shows at once.
 */
export function renderInApp(ui: ReactElement, { direction = "ltr" as "ltr" | "rtl" } = {}) {
    const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });

    return render(
        <QueryClientProvider client={queryClient}>
            <DirectionProvider initialDirection={direction} detectDirection={false}>
                <MantineProvider theme={theme} cssVariablesResolver={cssVariablesResolver}>
                    <Notifications />
                    {ui}
                </MantineProvider>
            </DirectionProvider>
        </QueryClientProvider>,
    );
}
