import { router } from "@inertiajs/react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { api, JSON_HEADERS } from "@/lib/api";
import type { components } from "@/types/api";

export type Navigation = components["schemas"]["Navigation"];

/** Outside an organization, or before it has loaded: nothing beyond what everyone has. */
const NOTHING: Navigation = {
    can_view_users: false,
    can_manage_roles: false,
    can_manage_groups: false,
    can_manage_organization: false,
    can_manage_plan: false,
    can_view_all_documents: false,
    can_view_all_workflows: false,
    can_reassign_folders: false,
    can_view_impersonation_logs: false,
    can_manage_notifications: false,
    show_folders: true,
    unread_notifications: 0,
};

const NAVIGATION = "navigation";

function navigationKey(userId: string | null | undefined, tenantId: string | null | undefined) {
    return [NAVIGATION, userId, tenantId] as const;
}

/**
 * What the sidebar and header offer the signed-in member here, kept for 30 seconds rather than
 * worked out on every page load. Keyed by person and organization, so impersonating or switching
 * never shows someone else's. `loading` says there's nothing to show yet, on a tab's first page.
 * The flags only decide which links to show: every page still checks.
 */
export function useNavigation(): Navigation & { loading: boolean } {
    const { user_id: userId, tenant_id: tenantId } = useSharedPageProps();
    const enabled = Boolean(userId && tenantId);

    const { data } = useQuery({
        queryKey: navigationKey(userId, tenantId),
        enabled,
        queryFn: async () => {
            const { data, error } = await api.GET("/navigation", { headers: JSON_HEADERS });
            // Never shown: the sidebar keeps what it had, and the next refetch tries again.
            if (!data) throw error ?? new Error();

            return data;
        },
        staleTime: 30_000,
    });

    return { ...(data ?? NOTHING), loading: enabled && !data };
}

/**
 * What waits for a platform admin, for the counts beside the platform sidebar's links: requests
 * and transfer slips for Billing. Only fetched on the platform domain.
 */
export function usePlatformNavigation(onPlatform: boolean): { billingWaiting: number } {
    const { user_id: userId } = useSharedPageProps();

    const { data } = useQuery({
        queryKey: [NAVIGATION, userId, "platform"],
        enabled: onPlatform && Boolean(userId),
        queryFn: async () => {
            const { data, error } = await api.GET("/platform/navigation", {
                headers: JSON_HEADERS,
            });
            if (!data) throw error ?? new Error();

            return data;
        },
        staleTime: 30_000,
    });

    return { billingWaiting: data?.billing_waiting ?? 0 };
}

/**
 * Looks again once a form or action changed something, which may have been the person's own
 * access, an organization setting or their notifications. Mounted once, by the layout.
 */
export function useNavigationRefresh() {
    const queryClient = useQueryClient();

    useEffect(
        () =>
            router.on("finish", (event) => {
                if (event.detail.visit.method !== "get") {
                    void queryClient.invalidateQueries({ queryKey: [NAVIGATION] });
                }
            }),
        [queryClient],
    );
}

/** Sets the bell's unread count, to a number or from the one it has. */
export function useSetUnreadNotifications() {
    const queryClient = useQueryClient();
    const { user_id: userId, tenant_id: tenantId } = useSharedPageProps();

    return (unread: number | ((count: number) => number)) =>
        queryClient.setQueryData<Navigation>(navigationKey(userId, tenantId), (current) =>
            current
                ? {
                      ...current,
                      unread_notifications:
                          typeof unread === "function"
                              ? unread(current.unread_notifications)
                              : unread,
                  }
                : current,
        );
}
