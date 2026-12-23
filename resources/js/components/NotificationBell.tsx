import { Link, router } from "@inertiajs/react";
import { useEchoPresence } from "@laravel/echo-react";
import {
    ActionIcon,
    Box,
    Button,
    Divider,
    EmptyState,
    Group,
    Indicator,
    Loader,
    Popover,
    ScrollArea,
    Stack,
    Text,
    UnstyledButton,
} from "@mantine/core";
import { IconBell, IconChecks } from "@tabler/icons-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { api, JSON_HEADERS } from "@/lib/api";
import { formatDate } from "@/lib/format";
import { showServerMessage } from "@/lib/messages";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

export type InboxItem = components["schemas"]["InboxItem"];

/** Marks one inbox notification read, or all of them, and returns how many are still unread. */
export async function markNotificationsRead(id?: string): Promise<number | null> {
    const { data } = await api.POST("/notification-reads", { headers: JSON_HEADERS, body: { id } });

    return data?.unread_count ?? null;
}

/** One inbox notification: bold until read. */
export function InboxEntry({
    item,
    onOpen,
}: {
    item: InboxItem;
    onOpen: (item: InboxItem) => void;
}) {
    const { t } = useTranslation("layout");
    // Email has no read state here; it's listed for reference.
    const unread = item.channel === "in_app" && !item.read_at;

    return (
        <UnstyledButton
            onClick={() => onOpen(item)}
            p="xs"
            style={{ borderRadius: "var(--mantine-radius-sm)" }}
            bg={unread ? "var(--mantine-primary-color-light)" : undefined}
        >
            <Group gap="xs" wrap="nowrap" align="flex-start">
                <Box
                    mt={6}
                    w={8}
                    h={8}
                    style={{
                        flexShrink: 0,
                        borderRadius: "50%",
                        background: unread ? "var(--mantine-primary-color-filled)" : "transparent",
                    }}
                />
                <Stack gap={2} style={{ minWidth: 0 }}>
                    <Text size="sm" fw={unread ? 600 : 400} lineClamp={1}>
                        {item.title}
                    </Text>
                    <Text size="xs" c="dimmed" lineClamp={2}>
                        {item.body}
                    </Text>
                    <Text size="xs" c="dimmed">
                        {item.channel === "email" ? t("bell.emailed") : ""}
                        {item.channel === "telegram" ? t("bell.sentToTelegram") : ""}
                        {formatDate(item.created_at)}
                    </Text>
                </Stack>
            </Group>
        </UnstyledButton>
    );
}

/** The bell in the header: the unread count, kept live over Reverb, and the latest notifications. */
export default function NotificationBell() {
    const { user_id: userId, tenant_id: tenantId, unread_notifications } = useSharedPageProps();

    if (!userId || !tenantId) return null;

    return (
        <Bell
            key={`${userId}:${tenantId}`}
            userId={userId}
            tenantId={tenantId}
            initialUnread={unread_notifications}
        />
    );
}

function Bell({
    userId,
    tenantId,
    initialUnread,
}: {
    userId: string;
    tenantId: string;
    initialUnread: number;
}) {
    const { t } = useTranslation("layout");
    const [unread, setUnread] = useState(initialUnread);
    const [items, setItems] = useState<InboxItem[] | null>(null);
    const [opened, setOpened] = useState(false);

    // Each page load brings the server's count, which also covers reads in other tabs.
    const [serverUnread, setServerUnread] = useState(initialUnread);
    if (serverUnread !== initialUnread) {
        setServerUnread(initialUnread);
        setUnread(initialUnread);
    }

    useEchoPresence<{ notification: InboxItem }>(
        `users.${userId}`,
        ".InboxNotificationArrived",
        ({ notification }) => {
            if (notification.tenant_id !== tenantId) return;

            setUnread((count) => count + 1);
            setItems((current) => (current ? [notification, ...current].slice(0, 8) : current));
            showServerMessage({
                type: "info",
                title: notification.title,
                message: notification.body,
            });
        },
    );

    async function load() {
        const { data } = await api.GET("/notifications/recent", { headers: JSON_HEADERS });

        if (data) {
            setItems(data.notifications);
            setUnread(data.unread_count);
        }
    }

    async function markRead(id?: string) {
        const now = new Date().toISOString();
        setItems(
            (current) =>
                current?.map((item) =>
                    (!id || item.id === id) && !item.read_at ? { ...item, read_at: now } : item,
                ) ?? null,
        );

        const count = await markNotificationsRead(id);
        if (count !== null) setUnread(count);
    }

    function open(item: InboxItem) {
        if (!item.read_at) void markRead(item.id);
        setOpened(false);
        if (item.path) router.visit(item.path);
    }

    return (
        <Popover
            opened={opened}
            onChange={setOpened}
            width={360}
            position="bottom-end"
            shadow="md"
            withinPortal
        >
            <Popover.Target>
                <Indicator
                    label={unread > 99 ? "99+" : unread}
                    size={16}
                    offset={4}
                    color="red"
                    disabled={unread === 0}
                >
                    <ActionIcon
                        variant="subtle"
                        color="gray"
                        size="lg"
                        aria-label={
                            unread ? t("bell.labelUnread", { count: unread }) : t("bell.label")
                        }
                        onClick={() => {
                            if (!opened) void load();
                            setOpened((current) => !current);
                        }}
                    >
                        <IconBell size={20} />
                    </ActionIcon>
                </Indicator>
            </Popover.Target>

            <Popover.Dropdown p={0}>
                <Group justify="space-between" px="sm" py="xs">
                    <Text fw={600} size="sm">
                        {t("bell.title")}
                    </Text>
                    <Button
                        size="compact-xs"
                        variant="subtle"
                        leftSection={<IconChecks size={14} />}
                        disabled={unread === 0}
                        onClick={() => void markRead()}
                    >
                        {t("bell.markAllRead")}
                    </Button>
                </Group>
                <Divider />

                <ScrollArea.Autosize mah={400}>
                    <Stack gap={2} p={4}>
                        {items === null ? (
                            <Group justify="center" p="md">
                                <Loader size="sm" />
                            </Group>
                        ) : items.length === 0 ? (
                            <EmptyState
                                p="md"
                                icon={<IconBell size={24} stroke={1.5} />}
                                description={t("bell.empty")}
                            />
                        ) : (
                            items.map((item) => (
                                <InboxEntry key={item.id} item={item} onOpen={open} />
                            ))
                        )}
                    </Stack>
                </ScrollArea.Autosize>

                <Divider />
                <Button
                    component={Link}
                    href={url.GET("/notifications")}
                    variant="subtle"
                    fullWidth
                    radius={0}
                    onClick={() => setOpened(false)}
                >
                    {t("bell.seeAll")}
                </Button>
            </Popover.Dropdown>
        </Popover>
    );
}
