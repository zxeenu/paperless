import { router, useForm } from "@inertiajs/react";
import {
    Button,
    Group,
    List,
    Modal,
    MultiSelect,
    Pagination,
    Select,
    Stack,
    Text,
    Title,
} from "@mantine/core";
import { IconEye, IconSend } from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import NotificationDeliveryFilters, {
    type DeliveryFilterValues,
    deliveryFilterQuery,
} from "@/components/NotificationDeliveryFilters";
import NotificationDeliveryTable from "@/components/NotificationDeliveryTable";
import NotificationPreview from "@/components/NotificationPreview";
import NotificationSettingsGrid, { CHANNEL_NAMES } from "@/components/NotificationSettingsGrid";
import PageHeader from "@/components/PageHeader";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformNotificationsPageProps"];

type Channel = components["schemas"]["NotificationChannel"];
type NotificationType = components["schemas"]["NotificationType"];

/**
 * Sends the admin test notifications in an organization they belong to: every language on every
 * channel, or for one type (`sample`), a sample of it in the languages and on the channels chosen.
 */
function SendTests({
    organizations,
    languages,
    channels,
    sample,
    onDone,
}: {
    organizations: PageProps["test_organizations"];
    languages: PageProps["test_languages"];
    channels: Channel[];
    sample?: NotificationType;
    onDone: () => void;
}) {
    const { t } = useTranslation("platform");
    const { t: tn } = useTranslation("notifications");
    const form = useForm<components["schemas"]["StoreNotificationTestRequest"]>({
        tenant_id: organizations[0]?.id ?? "",
        type: sample ?? null,
        languages: sample ? languages.map((language) => language.code) : null,
        channels: sample ? channels : null,
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/platform/notification-tests"), {
            preserveScroll: true,
            onSuccess: onDone,
        });
    }

    if (organizations.length === 0) {
        return <Text size="sm">{t("index.testNeedsAnOrganization")}</Text>;
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                {sample ? (
                    <Text size="sm">{t("index.sampleExplanation")}</Text>
                ) : (
                    <>
                        <Text size="sm">
                            {t("index.testExplanation", {
                                languages: languages.map((language) => language.name).join(", "),
                            })}
                        </Text>
                        <List size="sm" spacing={4}>
                            <List.Item>{t("index.testInApp")}</List.Item>
                            <List.Item>{t("index.testEmail")}</List.Item>
                            <List.Item>{t("index.testTelegram")}</List.Item>
                        </List>
                    </>
                )}
                <Select
                    label={t("index.testOrganization")}
                    description={t("index.testOrganizationDescription")}
                    data={organizations.map((organization) => ({
                        value: organization.id,
                        label: organization.name,
                    }))}
                    value={form.data.tenant_id}
                    onChange={(tenantId) => form.setData("tenant_id", tenantId ?? "")}
                    allowDeselect={false}
                    searchable
                    error={form.errors.tenant_id}
                />
                {sample && (
                    <>
                        <MultiSelect
                            label={t("index.testLanguages")}
                            data={languages.map((language) => ({
                                value: language.code,
                                label: language.name,
                            }))}
                            value={form.data.languages ?? []}
                            onChange={(codes) => form.setData("languages", codes)}
                            error={form.errors.languages}
                        />
                        <MultiSelect
                            label={t("index.testChannels")}
                            description={t("index.testChannelsDescription")}
                            data={channels.map((channel) => ({
                                value: channel,
                                label: tn(CHANNEL_NAMES[channel]),
                            }))}
                            value={form.data.channels ?? []}
                            onChange={(chosen) => form.setData("channels", chosen as Channel[])}
                            error={form.errors.channels}
                        />
                    </>
                )}
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("index.cancel")}
                    </Button>
                    <Button
                        type="submit"
                        loading={form.processing}
                        disabled={
                            !!sample &&
                            (!form.data.languages?.length || !form.data.channels?.length)
                        }
                        data-autofocus
                    >
                        {t("index.sendTests")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

export default function PlatformNotifications(props: PageProps) {
    const { t } = useTranslation("platform");

    const { filters } = props;
    const [testing, setTesting] = useState(false);
    // The type whose sample is being sent, with its label for the dialog's title.
    const [sampling, setSampling] = useState<{ type: NotificationType; label: string } | null>(
        null,
    );
    const [previewing, setPreviewing] = useState<{
        type: NotificationType;
        label: string;
    } | null>(null);
    const channels = [...new Set(props.settings.map((item) => item.channel))];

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
                actions={
                    <Button
                        variant="default"
                        size="sm"
                        leftSection={<IconSend size={16} stroke={1.5} />}
                        onClick={() => setTesting(true)}
                    >
                        {t("index.sendTestNotifications")}
                    </Button>
                }
            />

            <Modal
                opened={testing}
                onClose={() => setTesting(false)}
                title={t("index.sendTestNotifications")}
            >
                <SendTests
                    organizations={props.test_organizations}
                    languages={props.test_languages}
                    channels={channels}
                    onDone={() => setTesting(false)}
                />
            </Modal>

            <NotificationPreview
                scope="platform"
                preview={previewing}
                onClose={() => setPreviewing(null)}
            />

            <Modal
                opened={sampling !== null}
                onClose={() => setSampling(null)}
                title={t("index.sendASample", { name: sampling?.label ?? "" })}
            >
                {sampling && (
                    <SendTests
                        key={sampling.type}
                        organizations={props.test_organizations}
                        languages={props.test_languages}
                        channels={channels}
                        sample={sampling.type}
                        onDone={() => setSampling(null)}
                    />
                )}
            </Modal>

            <NotificationSettingsGrid
                items={props.settings}
                level="platform"
                actions={[
                    {
                        actions: [
                            {
                                key: "preview",
                                label: t("index.preview"),
                                icon: <IconEye size={16} stroke={1.5} />,
                                primary: true,
                                run: (row) => setPreviewing(row),
                            },
                            {
                                key: "send",
                                label: t("index.sendATest"),
                                icon: <IconSend size={16} stroke={1.5} />,
                                run: (row) => setSampling(row),
                            },
                        ],
                    },
                ]}
            />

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
