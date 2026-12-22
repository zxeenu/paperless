import { router } from "@inertiajs/react";
import {
    Anchor,
    Checkbox,
    Group,
    Paper,
    ScrollArea,
    SimpleGrid,
    Stack,
    Switch,
    Table,
    Text,
} from "@mantine/core";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { EnglishText } from "@/components/EnglishText";
import i18n from "@/i18n";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

export const CHANNEL_NAMES = {
    in_app: "notificationSettingsGrid.channels.inApp",
    email: "notificationSettingsGrid.channels.email",
    telegram: "notificationSettingsGrid.channels.telegram",
} as const;

type Item = components["schemas"]["NotificationSettingItem"];
type Level = "platform" | "organization" | "member";

/** Where a level saves (`PUT`) and clears (`DELETE`) its choice for one type and channel. */
function settingUrls(level: Level, { type, channel }: Item) {
    const init = { params: { path: { type, channel } } };
    switch (level) {
        case "platform":
            return {
                save: url.PUT("/platform/notification-settings/{type}/{channel}", init),
                clear: url.DELETE("/platform/notification-settings/{type}/{channel}", init),
            };
        case "organization":
            return {
                save: url.PUT("/organization/notification-settings/{type}/{channel}", init),
                clear: url.DELETE("/organization/notification-settings/{type}/{channel}", init),
            };
        case "member":
            return {
                save: url.PUT("/settings/notifications/{type}/{channel}", init),
                clear: url.DELETE("/settings/notifications/{type}/{channel}", init),
            };
    }
}

const BELOW: Record<Level, string | null> = {
    platform: i18n.t("notifications:notificationSettingsGrid.organizationsCanChange"),
    organization: i18n.t("notifications:notificationSettingsGrid.membersCanChange"),
    member: null,
};

const INHERITS_FROM: Record<Level, string> = {
    platform: "Default",
    organization: i18n.t("notifications:notificationSettingsGrid.followsThePlatform"),
    member: i18n.t("notifications:notificationSettingsGrid.followsYourOrganization"),
};

const DECIDED_BY: Record<Item["decided_by"], string> = {
    default: i18n.t("notifications:notificationSettingsGrid.setByDefault"),
    platform: i18n.t("notifications:notificationSettingsGrid.setByPlatformAdmins"),
    organization: i18n.t("notifications:notificationSettingsGrid.setByYourOrganization"),
    user: i18n.t("notifications:notificationSettingsGrid.yourChoice"),
};

function Cell({ item, level }: { item: Item; level: Level }) {
    const { t } = useTranslation("notifications");

    const options = { preserveScroll: true, preserveState: true };

    function save(next: { enabled?: boolean; overridable?: boolean }) {
        router.put(
            settingUrls(level, item).save,
            level === "member"
                ? { enabled: next.enabled ?? item.enabled }
                : {
                      enabled: next.enabled ?? item.enabled,
                      overridable: next.overridable ?? item.overridable,
                  },
            options,
        );
    }

    const below = BELOW[level];

    return (
        <Stack gap={6}>
            <Switch
                checked={item.enabled}
                disabled={!item.can_change}
                onChange={(event) => save({ enabled: event.currentTarget.checked })}
                label={
                    item.enabled
                        ? t("notificationSettingsGrid.on")
                        : t("notificationSettingsGrid.off")
                }
                aria-label={t("notificationSettingsGrid.by", {
                    label: item.label,
                    channelLabel: t(CHANNEL_NAMES[item.channel]),
                })}
            />
            {below && item.can_change && (
                <Checkbox
                    size="xs"
                    checked={item.overridable}
                    onChange={(event) => save({ overridable: event.currentTarget.checked })}
                    label={below}
                />
            )}
            {item.can_change ? (
                item.is_set ? (
                    <Anchor
                        component="button"
                        size="xs"
                        ta="left"
                        onClick={() => router.delete(settingUrls(level, item).clear, options)}
                    >
                        {level === "platform"
                            ? t("notificationSettingsGrid.resetToDefault")
                            : INHERITS_FROM[level].replace("Follows", "Follow")}
                    </Anchor>
                ) : (
                    <Text size="xs" c="dimmed">
                        {INHERITS_FROM[level]}
                    </Text>
                )
            ) : (
                <Text size="xs" c="dimmed">
                    {DECIDED_BY[item.decided_by]}
                </Text>
            )}
        </Stack>
    );
}

/**
 * Every notification and channel, as one level sees them. Each change saves at once; a level
 * above that allows no changes leaves the switch disabled and says who decided.
 */
export default function NotificationSettingsGrid({
    items,
    level,
    rowAction,
}: {
    items: Item[];
    level: Level;
    /** Something to do with one notification type, at the end of its row. */
    rowAction?: (type: Item["type"], label: string) => ReactNode;
}) {
    const { t } = useTranslation("notifications");

    const channels = [
        ...new Map(items.map((item) => [item.channel, t(CHANNEL_NAMES[item.channel])])).entries(),
    ];
    const types = [...new Map(items.map((item) => [item.type, item])).values()];

    const cellFor = (type: string, channel: string) =>
        items.find((candidate) => candidate.type === type && candidate.channel === channel);

    return (
        <>
            {/* On a phone each notification is a card, with its channels beneath it. */}
            <Stack gap="xs" hiddenFrom="sm">
                {types.map((type) => (
                    <Paper key={type.type} withBorder radius="sm" p="sm">
                        <Text size="sm" fw={500}>
                            <EnglishText>{type.label}</EnglishText>
                        </Text>
                        <Text size="xs" c="dimmed" mb="sm">
                            <EnglishText>{type.description}</EnglishText>
                        </Text>
                        <SimpleGrid cols={2} spacing="sm">
                            {channels.map(([channel, label]) => {
                                const item = cellFor(type.type, channel);
                                return (
                                    <Stack key={channel} gap={4}>
                                        <Text size="xs" fw={600}>
                                            {label}
                                        </Text>
                                        {item && <Cell item={item} level={level} />}
                                    </Stack>
                                );
                            })}
                        </SimpleGrid>
                        {rowAction && (
                            <Group justify="flex-end" mt="sm">
                                {rowAction(type.type, type.label)}
                            </Group>
                        )}
                    </Paper>
                ))}
            </Stack>

            <Paper withBorder radius="sm" visibleFrom="sm">
                <ScrollArea>
                    <Table verticalSpacing="sm" horizontalSpacing="md" miw={560}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>{t("notificationSettingsGrid.notification")}</Table.Th>
                                {channels.map(([channel, label]) => (
                                    <Table.Th key={channel} w={240}>
                                        {label}
                                    </Table.Th>
                                ))}
                                {rowAction && <Table.Th w={1} />}
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {types.map((type) => (
                                <Table.Tr key={type.type}>
                                    <Table.Td>
                                        <Text size="sm" fw={500}>
                                            <EnglishText>{type.label}</EnglishText>
                                        </Text>
                                        <Text size="xs" c="dimmed">
                                            <EnglishText>{type.description}</EnglishText>
                                        </Text>
                                    </Table.Td>
                                    {channels.map(([channel]) => {
                                        const item = cellFor(type.type, channel);

                                        return (
                                            <Table.Td
                                                key={channel}
                                                style={{ verticalAlign: "top" }}
                                            >
                                                {item && <Cell item={item} level={level} />}
                                            </Table.Td>
                                        );
                                    })}
                                    {rowAction && (
                                        <Table.Td style={{ verticalAlign: "top" }}>
                                            {rowAction(type.type, type.label)}
                                        </Table.Td>
                                    )}
                                </Table.Tr>
                            ))}
                        </Table.Tbody>
                    </Table>
                </ScrollArea>
            </Paper>
        </>
    );
}
