import { router } from "@inertiajs/react";
import { useEchoPresence } from "@laravel/echo-react";
import { Button, EmptyState, Group, Paper, SegmentedControl, Stack } from "@mantine/core";
import { IconBell, IconChecks } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import ListFooter from "@/components/ListFooter";
import { InboxEntry, type InboxItem, markNotificationsRead } from "@/components/NotificationBell";
import PageHeader from "@/components/PageHeader";
import { useSetUnreadNotifications } from "@/hooks/use-navigation";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["InboxPageProps"];
type Channel = components["schemas"]["InboxChannel"];

/** Reloads the list when a notification arrives for this organization. */
function ArrivalListener({ userId, tenantId }: { userId: string; tenantId: string }) {
    useEchoPresence<{ notification: InboxItem }>(
        `users.${userId}`,
        ".InboxNotificationArrived",
        ({ notification }) => {
            if (notification.tenant_id === tenantId) router.reload();
        },
    );

    return null;
}

export default function NotificationsIndex(props: PageProps) {
    const { t } = useTranslation("notifications");

    const { filters } = props;
    const { user_id: userId, tenant_id: tenantId } = useSharedPageProps();
    const setUnread = useSetUnreadNotifications();

    async function markRead(id?: string) {
        const count = await markNotificationsRead(id);
        if (count !== null) setUnread(count);
    }

    function visit(next: { unread?: boolean; page?: number; channel?: Channel }) {
        const channel = next.channel ?? filters.channel;
        const unread = channel === "in_app" && (next.unread ?? filters.unread);

        router.get(
            url.GET("/notifications"),
            {
                ...(channel !== "in_app" ? { channel } : {}),
                ...(unread ? { unread: true } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    async function open(item: InboxItem) {
        if (item.channel === "in_app" && !item.read_at) await markRead(item.id);
        if (item.path) router.visit(item.path);
        else router.reload();
    }

    return (
        <Stack gap="lg">
            {userId && tenantId && (
                <ArrivalListener key={userId} userId={userId} tenantId={tenantId} />
            )}

            <PageHeader
                title={t("index.title")}
                description={t("index.whatYouVeBeen")}
                actions={
                    <Button
                        variant="light"
                        leftSection={<IconChecks size={16} />}
                        disabled={props.unread_count === 0}
                        onClick={async () => {
                            await markRead();
                            router.reload();
                        }}
                    >
                        {t("index.markAllRead")}
                    </Button>
                }
            />

            <Group justify="space-between">
                <SegmentedControl
                    value={filters.channel}
                    onChange={(value) => visit({ channel: value as Channel, page: 1 })}
                    data={[
                        { value: "in_app", label: t("index.inTheApp") },
                        { value: "email", label: t("index.emailedToYou") },
                        ...(props.telegram_available || filters.channel === "telegram"
                            ? [{ value: "telegram", label: t("index.sentToTelegram") }]
                            : []),
                        {
                            value: "all",
                            label:
                                props.telegram_available || filters.channel === "telegram"
                                    ? t("index.all")
                                    : t("index.both"),
                        },
                    ]}
                />
                {filters.channel === "in_app" && (
                    <SegmentedControl
                        value={filters.unread ? "unread" : "all"}
                        onChange={(value) => visit({ unread: value === "unread", page: 1 })}
                        data={[
                            { value: "all", label: t("index.all") },
                            {
                                value: "unread",
                                label: t("index.unread", { unreadCount: props.unread_count }),
                            },
                        ]}
                    />
                )}
            </Group>

            {props.notifications.length === 0 ? (
                <Paper withBorder radius="sm">
                    <EmptyState
                        py="xl"
                        px="md"
                        icon={<IconBell size={32} stroke={1.5} />}
                        title={
                            filters.unread
                                ? t("index.youReAllCaught")
                                : filters.channel === "email"
                                  ? t("index.nothingHasBeenEmailed")
                                  : filters.channel === "telegram"
                                    ? t("index.nothingHasBeenSent")
                                    : t("index.noNotificationsYet")
                        }
                    />
                </Paper>
            ) : (
                <Paper withBorder radius="sm" p={4}>
                    <Stack gap={2}>
                        {props.notifications.map((item) => (
                            <InboxEntry key={item.id} item={item} onOpen={open} />
                        ))}
                    </Stack>
                </Paper>
            )}

            <ListFooter
                label={t("index.notifications", { count: props.total })}
                page={props.current_page}
                lastPage={props.last_page}
                onChange={(page) => visit({ page })}
            />
        </Stack>
    );
}
