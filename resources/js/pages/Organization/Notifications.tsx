import { router } from "@inertiajs/react";
import { Group, Pagination, Stack, Text, Title } from "@mantine/core";
import { IconEye } from "@tabler/icons-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import NotificationDeliveryFilters, {
    type DeliveryFilterValues,
    deliveryFilterQuery,
} from "@/components/NotificationDeliveryFilters";
import NotificationDeliveryTable from "@/components/NotificationDeliveryTable";
import NotificationPreview from "@/components/NotificationPreview";
import NotificationSettingsGrid from "@/components/NotificationSettingsGrid";
import PageHeader from "@/components/PageHeader";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["OrganizationNotificationsPageProps"];

export default function OrganizationNotifications(props: PageProps) {
    const { t } = useTranslation("notifications");

    const { filters } = props;
    const [previewing, setPreviewing] = useState<{
        type: components["schemas"]["NotificationType"];
        label: string;
    } | null>(null);
    const values: DeliveryFilterValues = {
        user_id: filters.user_id,
        channel: filters.channel,
        type: filters.type,
    };

    function visit(next: DeliveryFilterValues, page = 1) {
        router.get(
            url.GET("/organization/notifications"),
            { ...deliveryFilterQuery(next), ...(page > 1 ? { page } : {}) },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("notifications.title")}
                description={t("notifications.chooseWhichNotificationsThe")}
            />

            <NotificationSettingsGrid
                items={props.settings}
                level="organization"
                actions={[
                    {
                        actions: [
                            {
                                key: "preview",
                                label: t("preview.label"),
                                icon: <IconEye size={16} stroke={1.5} />,
                                primary: true,
                                run: (row) => setPreviewing(row),
                            },
                        ],
                    },
                ]}
            />

            <NotificationPreview
                scope="organization"
                preview={previewing}
                onClose={() => setPreviewing(null)}
            />

            <Group justify="space-between" align="flex-end">
                <Stack gap="xs">
                    <Title order={4}>{t("notifications.sent")}</Title>
                    <Text size="sm" c="dimmed">
                        {t("notifications.everyNotificationForThe")}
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
                retryPath={(delivery) =>
                    url.POST("/notification-deliveries/{notification_delivery}/retries", {
                        params: { path: { notification_delivery: delivery.id } },
                    })
                }
            />

            {props.last_page > 1 && (
                <Group justify="space-between">
                    <Text size="sm" c="dimmed">
                        {t("notifications.notifications", { count: props.total })}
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
