import { router } from "@inertiajs/react";
import { Group, Pagination, Select, Stack, Text, Title } from "@mantine/core";
import { useTranslation } from "react-i18next";
import NotificationDeliveryFilters, {
    type DeliveryFilterValues,
    deliveryFilterQuery,
} from "@/components/NotificationDeliveryFilters";
import NotificationDeliveryTable from "@/components/NotificationDeliveryTable";
import NotificationSettingsGrid from "@/components/NotificationSettingsGrid";
import PageHeader from "@/components/PageHeader";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformNotificationsPageProps"];

export default function PlatformNotifications(props: PageProps) {
    const { t } = useTranslation("platform");

    const { filters } = props;

    const values: DeliveryFilterValues = {
        user_id: filters.user_id,
        channel: filters.channel,
        type: filters.type,
    };

    function visit(next: { tenant_id?: string | null; page?: number } & DeliveryFilterValues) {
        const tenantId = next.tenant_id === undefined ? filters.tenant_id : next.tenant_id;

        router.get(
            url.GET("/platform/notifications"),
            {
                ...(tenantId ? { tenant_id: tenantId } : {}),
                ...deliveryFilterQuery({ ...values, ...next }),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("index.notificationsTitle")}
                description={t("index.turnEachNotificationOn")}
            />

            <NotificationSettingsGrid items={props.settings} level="platform" />

            <Group justify="space-between" align="flex-end">
                <Stack gap="xs">
                    <Title order={4}>{t("index.sent")}</Title>
                    <Text size="sm" c="dimmed">
                        {t("index.everyNotificationInEvery")}
                    </Text>
                </Stack>
            </Group>

            <Group gap="xs" wrap="wrap">
                <Select
                    placeholder={t("index.everyOrganization")}
                    data={props.tenant_options.map((tenant) => ({
                        value: tenant.id,
                        label: tenant.name,
                    }))}
                    value={filters.tenant_id ?? null}
                    onChange={(tenantId) => visit({ tenant_id: tenantId, user_id: null })}
                    searchable
                    clearable
                    w={{ base: "100%", sm: 240 }}
                    aria-label={t("index.organization")}
                />
                <NotificationDeliveryFilters
                    people={props.members}
                    chosen={props.filtered_user}
                    typeOptions={props.type_options}
                    values={values}
                    onChange={(next) => visit(next)}
                />
            </Group>

            <NotificationDeliveryTable
                deliveries={props.deliveries}
                extraColumn={{
                    label: t("index.organization"),
                    render: (delivery) => (
                        <Text size="sm">
                            {props.tenant_options.find((tenant) => tenant.id === delivery.tenant_id)
                                ?.name ?? "—"}
                        </Text>
                    ),
                }}
                retryPath={(delivery) =>
                    url.POST("/platform/notification-deliveries/{notification_delivery}/retries", {
                        params: { path: { notification_delivery: delivery.id } },
                    })
                }
            />

            {props.last_page > 1 && (
                <Group justify="space-between">
                    <Text size="sm" c="dimmed">
                        {t("index.notifications", { count: props.total })}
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
