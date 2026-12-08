import { router } from "@inertiajs/react";
import { Group, Pagination, Select, Stack, Text, Title } from "@mantine/core";
import NotificationDeliveryTable from "@/components/NotificationDeliveryTable";
import NotificationSettingsGrid from "@/components/NotificationSettingsGrid";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformNotificationsPageProps"];

export default function PlatformNotifications(props: PageProps) {
    const { filters } = props;

    function visit(next: { tenant_id?: string | null; page?: number }) {
        const tenantId = next.tenant_id === undefined ? filters.tenant_id : next.tenant_id;

        router.get(
            "/platform/notifications",
            {
                ...(tenantId ? { tenant_id: tenantId } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Turn each notification on or off for every organization, and choose whether organizations can change it."
            />

            <NotificationSettingsGrid items={props.settings} level="platform" />

            <Group justify="space-between" align="flex-end">
                <Stack gap="xs">
                    <Title order={4}>Sent</Title>
                    <Text size="sm" c="dimmed">
                        Every notification in every organization, and the ones a setting turned off.
                        Email is only written to the log until email sending is set up.
                    </Text>
                </Stack>
                <Select
                    placeholder="Every organization"
                    data={props.tenant_options.map((tenant) => ({
                        value: tenant.id,
                        label: tenant.name,
                    }))}
                    value={filters.tenant_id ?? null}
                    onChange={(tenantId) => visit({ tenant_id: tenantId })}
                    searchable
                    clearable
                    w={{ base: "100%", sm: 240 }}
                    aria-label="Organization"
                />
            </Group>

            <NotificationDeliveryTable
                deliveries={props.deliveries}
                extraColumn={{
                    label: "Organization",
                    render: (delivery) => (
                        <Text size="sm">
                            {props.tenant_options.find((tenant) => tenant.id === delivery.tenant_id)
                                ?.name ?? "—"}
                        </Text>
                    ),
                }}
            />

            {props.last_page > 1 && (
                <Group justify="space-between">
                    <Text size="sm" c="dimmed">
                        {props.total} notifications
                    </Text>
                    <Pagination
                        total={props.last_page}
                        value={props.current_page}
                        onChange={(page) => visit({ page })}
                    />
                </Group>
            )}
        </Stack>
    );
}
