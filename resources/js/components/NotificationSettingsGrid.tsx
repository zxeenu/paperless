import { router } from "@inertiajs/react";
import { Anchor, Checkbox, Paper, ScrollArea, Stack, Switch, Table, Text } from "@mantine/core";
import { useTranslation } from "react-i18next";
import { EnglishText } from "@/components/EnglishText";
import i18n from "@/i18n";
import type { components } from "@/types/api";

type Item = components["schemas"]["NotificationSettingItem"];
type Level = "platform" | "organization" | "member";

const BASE_PATH: Record<Level, string> = {
    platform: "/platform/notification-settings",
    organization: "/organization/notification-settings",
    member: "/settings/notifications",
};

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

    const path = `${BASE_PATH[level]}/${item.type}/${item.channel}`;
    const options = { preserveScroll: true, preserveState: true };

    function save(next: { enabled?: boolean; overridable?: boolean }) {
        router.put(
            path,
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
                    channelLabel: item.channel_label,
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
                        onClick={() => router.delete(path, options)}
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
}: {
    items: Item[];
    level: Level;
}) {
    const { t } = useTranslation("notifications");

    const channels = [
        ...new Map(items.map((item) => [item.channel, item.channel_label])).entries(),
    ];
    const types = [...new Map(items.map((item) => [item.type, item])).values()];

    return (
        <Paper withBorder radius="sm">
            <ScrollArea>
                <Table verticalSpacing="sm" horizontalSpacing="md" miw={560}>
                    <Table.Thead>
                        <Table.Tr>
                            <Table.Th>{t("notificationSettingsGrid.notification")}</Table.Th>
                            {channels.map(([channel, label]) => (
                                <Table.Th key={channel} w={200}>
                                    {label}
                                </Table.Th>
                            ))}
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
                                    const item = items.find(
                                        (candidate) =>
                                            candidate.type === type.type &&
                                            candidate.channel === channel,
                                    );

                                    return (
                                        <Table.Td key={channel} style={{ verticalAlign: "top" }}>
                                            {item && <Cell item={item} level={level} />}
                                        </Table.Td>
                                    );
                                })}
                            </Table.Tr>
                        ))}
                    </Table.Tbody>
                </Table>
            </ScrollArea>
        </Paper>
    );
}
