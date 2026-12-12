import { router } from "@inertiajs/react";
import { Group, Pagination, Stack, Text, Title } from "@mantine/core";
import NotificationDeliveryFilters, {
    type DeliveryFilterValues,
    deliveryFilterQuery,
} from "@/components/NotificationDeliveryFilters";
import NotificationDeliveryTable from "@/components/NotificationDeliveryTable";
import NotificationSettingsGrid from "@/components/NotificationSettingsGrid";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["OrganizationNotificationsPageProps"];

export default function OrganizationNotifications(props: PageProps) {
    const { filters } = props;
    const values: DeliveryFilterValues = {
        user_id: filters.user_id,
        channel: filters.channel,
        type: filters.type,
    };

    function visit(next: DeliveryFilterValues, page = 1) {
        router.get(
            "/organization/notifications",
            { ...deliveryFilterQuery(next), ...(page > 1 ? { page } : {}) },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Choose which notifications the organization's members get, and whether they can change that. Platform admins decide some for every organization."
            />

            <NotificationSettingsGrid items={props.settings} level="organization" />

            <Group justify="space-between" align="flex-end">
                <Stack gap="xs">
                    <Title order={4}>Sent</Title>
                    <Text size="sm" c="dimmed">
                        Every notification for the organization's members, in the app and by email,
                        and the ones a setting turned off.
                    </Text>
                </Stack>
                <NotificationDeliveryFilters
                    people={props.members}
                    typeOptions={props.type_options}
                    values={values}
                    onChange={(next) => visit(next)}
                />
            </Group>

            <NotificationDeliveryTable
                deliveries={props.deliveries}
                retryPath={(delivery) => `/notification-deliveries/${delivery.id}/retries`}
            />

            {props.last_page > 1 && (
                <Group justify="space-between">
                    <Text size="sm" c="dimmed">
                        {props.total} notifications
                    </Text>
                    <Pagination
                        total={props.last_page}
                        value={props.current_page}
                        onChange={(page) => visit(values, page)}
                    />
                </Group>
            )}
        </Stack>
    );
}
