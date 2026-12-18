import { router } from "@inertiajs/react";
import {
    Badge,
    Button,
    Group,
    Paper,
    ScrollArea,
    Stack,
    Table,
    Text,
    Tooltip,
} from "@mantine/core";
import { IconBell } from "@tabler/icons-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import OwnerCell from "@/components/OwnerCell";
import i18n from "@/i18n";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type Delivery = components["schemas"]["NotificationDeliveryItem"];

const CHANNEL_LABELS: Record<Delivery["channel"], string> = {
    in_app: i18n.t("notifications:notificationDeliveryTable.inApp"),
    email: i18n.t("notifications:notificationDeliveryTable.email"),
    telegram: "Telegram",
};

const SKIPPED_BY: Record<NonNullable<Delivery["skipped_by"]>, string> = {
    default: i18n.t("notifications:notificationDeliveryTable.turnedOffByDefault"),
    platform: i18n.t("notifications:notificationDeliveryTable.turnedOffByPlatform"),
    organization: i18n.t("notifications:notificationDeliveryTable.turnedOffByOrganization"),
    user: i18n.t("notifications:notificationDeliveryTable.turnedOffByThem"),
};

const SKIP_REASONS: Record<Exclude<NonNullable<Delivery["skip_reason"]>, "setting">, string> = {
    telegram_off: i18n.t("notifications:notificationDeliveryTable.telegramIsTurnedOff"),
    not_opted_in: i18n.t("notifications:notificationDeliveryTable.theOrganizationDoesnT"),
    not_connected: i18n.t("notifications:notificationDeliveryTable.theyHavenTConnected"),
    not_member: i18n.t("notifications:notificationDeliveryTable.theyArenTA"),
};

function skippedBecause(delivery: Delivery): string {
    if (delivery.skip_reason && delivery.skip_reason !== "setting") {
        return SKIP_REASONS[delivery.skip_reason];
    }
    return SKIPPED_BY[delivery.skipped_by ?? "default"];
}

function Status({ delivery }: { delivery: Delivery }) {
    const { t } = useTranslation("notifications");

    if (delivery.status === "skipped") {
        return (
            <Tooltip label={skippedBecause(delivery)}>
                <Badge color="gray" variant="light" size="sm">
                    {t("notificationDeliveryTable.skipped")}
                </Badge>
            </Tooltip>
        );
    }

    if (delivery.status === "pending") {
        const label = delivery.last_error
            ? t("notificationDeliveryTable.attemptFailedItWill", {
                  attempts: delivery.attempts,
                  lastError: delivery.last_error,
              })
            : t("notificationDeliveryTable.waitingToBeSent");
        return (
            <Tooltip label={label} multiline maw={360}>
                <Badge color="yellow" variant="light" size="sm">
                    {delivery.last_error
                        ? t("notificationDeliveryTable.retrying")
                        : t("notificationDeliveryTable.sending")}
                </Badge>
            </Tooltip>
        );
    }

    if (delivery.status === "failed") {
        return (
            <Tooltip
                label={t("notificationDeliveryTable.notSent", {
                    error: delivery.last_error ?? t("notificationDeliveryTable.unknownError"),
                })}
                multiline
                maw={360}
            >
                <Badge color="red" variant="light" size="sm">
                    {t("notificationDeliveryTable.failed")}
                </Badge>
            </Tooltip>
        );
    }

    if (delivery.channel === "in_app") {
        return (
            <Badge color={delivery.read_at ? "green" : "blue"} variant="light" size="sm">
                {delivery.read_at
                    ? t("notificationDeliveryTable.read")
                    : t("notificationDeliveryTable.unread")}
            </Badge>
        );
    }

    return (
        <Badge color="green" variant="light" size="sm">
            {t("notificationDeliveryTable.sent")}
        </Badge>
    );
}

/**
 * What was sent to whom, on which channel, skipped and why, waiting to be sent, or failed and
 * why. `extraColumn` adds a column after the time, such as the organization on the platform;
 * `retryPath` offers to send a failed one again.
 */
export default function NotificationDeliveryTable({
    deliveries,
    extraColumn,
    retryPath,
}: {
    deliveries: Delivery[];
    extraColumn?: { label: string; render: (delivery: Delivery) => ReactNode };
    retryPath?: (delivery: Delivery) => string;
}) {
    const { t } = useTranslation("notifications");

    if (deliveries.length === 0) {
        return (
            <Paper withBorder radius="sm">
                <Stack align="center" py="xl" px="md" gap="xs">
                    <IconBell size={32} stroke={1.5} color="gray" />
                    <Text size="sm" fw={500}>
                        {t("notificationDeliveryTable.nothingHasBeenSent")}
                    </Text>
                </Stack>
            </Paper>
        );
    }

    return (
        <Paper withBorder radius="sm">
            <ScrollArea>
                <Table verticalSpacing="sm" horizontalSpacing="md" miw={760}>
                    <Table.Thead>
                        <Table.Tr>
                            <Table.Th>{t("notificationDeliveryTable.when")}</Table.Th>
                            {extraColumn && <Table.Th>{extraColumn.label}</Table.Th>}
                            <Table.Th>{t("notificationDeliveryTable.to")}</Table.Th>
                            <Table.Th>{t("notificationDeliveryTable.notification")}</Table.Th>
                            <Table.Th>{t("notificationDeliveryTable.channel")}</Table.Th>
                            <Table.Th>{t("notificationDeliveryTable.status")}</Table.Th>
                        </Table.Tr>
                    </Table.Thead>
                    <Table.Tbody>
                        {deliveries.map((delivery) => (
                            <Table.Tr key={delivery.id}>
                                <Table.Td>
                                    <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                        {formatDate(delivery.created_at)}
                                    </Text>
                                </Table.Td>
                                {extraColumn && <Table.Td>{extraColumn.render(delivery)}</Table.Td>}
                                <Table.Td>
                                    <OwnerCell owner={delivery.user} />
                                </Table.Td>
                                <Table.Td>
                                    <Text size="sm" fw={500} lineClamp={1}>
                                        {delivery.title}
                                    </Text>
                                    <Text size="xs" c="dimmed" lineClamp={1}>
                                        {delivery.body}
                                    </Text>
                                </Table.Td>
                                <Table.Td>
                                    <Text size="sm">{CHANNEL_LABELS[delivery.channel]}</Text>
                                </Table.Td>
                                <Table.Td>
                                    <Group gap="xs" wrap="nowrap">
                                        <Status delivery={delivery} />
                                        {retryPath && delivery.status === "failed" && (
                                            <Button
                                                size="compact-xs"
                                                variant="subtle"
                                                onClick={() =>
                                                    router.post(
                                                        retryPath(delivery),
                                                        {},
                                                        { preserveScroll: true },
                                                    )
                                                }
                                            >
                                                {t("notificationDeliveryTable.retry")}
                                            </Button>
                                        )}
                                    </Group>
                                </Table.Td>
                            </Table.Tr>
                        ))}
                    </Table.Tbody>
                </Table>
            </ScrollArea>
        </Paper>
    );
}
