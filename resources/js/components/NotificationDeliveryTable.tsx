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
import OwnerCell from "@/components/OwnerCell";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type Delivery = components["schemas"]["NotificationDeliveryItem"];

const CHANNEL_LABELS: Record<Delivery["channel"], string> = {
    in_app: "In app",
    email: "Email",
    telegram: "Telegram",
};

const SKIPPED_BY: Record<NonNullable<Delivery["skipped_by"]>, string> = {
    default: "by default",
    platform: "by platform admins",
    organization: "by the organization",
    user: "by them",
};

const SKIP_REASONS: Record<Exclude<NonNullable<Delivery["skip_reason"]>, "setting">, string> = {
    telegram_off: "Telegram is turned off for the platform",
    not_opted_in: "The organization doesn't send notifications to Telegram",
    not_connected: "They haven't connected Telegram",
    not_member: "They aren't a member of the organization",
};

function skippedBecause(delivery: Delivery): string {
    if (delivery.skip_reason && delivery.skip_reason !== "setting") {
        return SKIP_REASONS[delivery.skip_reason];
    }
    return `Turned off ${SKIPPED_BY[delivery.skipped_by ?? "default"]}`;
}

function Status({ delivery }: { delivery: Delivery }) {
    if (delivery.status === "skipped") {
        return (
            <Tooltip label={skippedBecause(delivery)}>
                <Badge color="gray" variant="light" size="sm">
                    Skipped
                </Badge>
            </Tooltip>
        );
    }

    if (delivery.status === "pending") {
        const label = delivery.last_error
            ? `Attempt ${delivery.attempts} failed: ${delivery.last_error}. It will be tried again.`
            : "Waiting to be sent";
        return (
            <Tooltip label={label} multiline maw={360}>
                <Badge color="yellow" variant="light" size="sm">
                    {delivery.last_error ? "Retrying" : "Sending"}
                </Badge>
            </Tooltip>
        );
    }

    if (delivery.status === "failed") {
        return (
            <Tooltip
                label={`Not sent: ${delivery.last_error ?? "unknown error"}`}
                multiline
                maw={360}
            >
                <Badge color="red" variant="light" size="sm">
                    Failed
                </Badge>
            </Tooltip>
        );
    }

    if (delivery.channel === "in_app") {
        return (
            <Badge color={delivery.read_at ? "green" : "blue"} variant="light" size="sm">
                {delivery.read_at ? "Read" : "Unread"}
            </Badge>
        );
    }

    return (
        <Badge color="green" variant="light" size="sm">
            Sent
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
    if (deliveries.length === 0) {
        return (
            <Paper withBorder radius="sm">
                <Stack align="center" py="xl" px="md" gap="xs">
                    <IconBell size={32} stroke={1.5} color="gray" />
                    <Text size="sm" fw={500}>
                        Nothing has been sent yet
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
                            <Table.Th>When</Table.Th>
                            {extraColumn && <Table.Th>{extraColumn.label}</Table.Th>}
                            <Table.Th>To</Table.Th>
                            <Table.Th>Notification</Table.Th>
                            <Table.Th>Channel</Table.Th>
                            <Table.Th>Status</Table.Th>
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
                                                Retry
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
