import { router } from "@inertiajs/react";
import { Group, Pagination, Stack, Text, Title } from "@mantine/core";
import NotificationDeliveryTable from "@/components/NotificationDeliveryTable";
import NotificationSettingsGrid from "@/components/NotificationSettingsGrid";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["OrganizationNotificationsPageProps"];

export default function OrganizationNotifications(props: PageProps) {
    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Choose which notifications the organization's members get, and whether they can change that. Platform admins decide some for every organization."
            />

            <NotificationSettingsGrid items={props.settings} level="organization" />

            <Stack gap="xs">
                <Title order={4}>Sent</Title>
                <Text size="sm" c="dimmed">
                    Every notification for the organization's members, and the ones a setting turned
                    off. Email is only written to the log until email sending is set up.
                </Text>
            </Stack>

            <NotificationDeliveryTable deliveries={props.deliveries} />

            {props.last_page > 1 && (
                <Group justify="space-between">
                    <Text size="sm" c="dimmed">
                        {props.total} notifications
                    </Text>
                    <Pagination
                        total={props.last_page}
                        value={props.current_page}
                        onChange={(page) =>
                            router.get("/organization/notifications", page > 1 ? { page } : {}, {
                                preserveState: true,
                                preserveScroll: true,
                                replace: true,
                            })
                        }
                    />
                </Group>
            )}
        </Stack>
    );
}
