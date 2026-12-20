import { Link, router } from "@inertiajs/react";
import { Badge, Button, Group, Paper, ScrollArea, Stack, Table, Text } from "@mantine/core";
import { modals } from "@mantine/modals";
import { IconHistory, IconUserCheck, IconUserOff } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import { showInvitationLink } from "@/components/Invitations";
import PageHeader from "@/components/PageHeader";
import UsersTabs from "@/components/UsersTabs";
import i18n from "@/i18n";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["RemovedUsersPageProps"];
type RemovedUser = PageProps["users"][number];

function whatComesBack(user: RemovedUser) {
    const roles = i18n.t("users:removed.roleCount", { count: user.roles_to_restore });
    const grants = i18n.t("users:removed.grantCount", { count: user.grants_to_restore });
    const restored =
        user.roles_to_restore > 0 && user.grants_to_restore > 0
            ? i18n.t("users:removed.rolesAndGrants", { roles, grants })
            : user.roles_to_restore > 0
              ? roles
              : user.grants_to_restore > 0
                ? grants
                : null;

    return restored
        ? i18n.t("users:removed.theirSwitchBackOn", { what: restored })
        : i18n.t("users:removed.theyHadNoRoles");
}

function reactivate(user: RemovedUser) {
    modals.openConfirmModal({
        title: i18n.t("users:removed.reactivate", { name: user.name }),
        children: (
            <Stack gap="xs">
                <Text size="sm">
                    {i18n.t("users:removed.becomesAMemberAgain", {
                        name: user.name,
                        user: whatComesBack(user),
                    })}
                </Text>
                <Text size="sm" c="dimmed">
                    {i18n.t("users:removed.groupsAndFoldersShared")}
                </Text>
                {user.disabled && (
                    <Text size="sm" c="orange">
                        {i18n.t("users:removed.theirAccountIsDisabled")}
                    </Text>
                )}
            </Stack>
        ),
        labels: {
            confirm: i18n.t("users:removed.reactivate2"),
            cancel: i18n.t("users:removed.cancel"),
        },
        onConfirm: () =>
            router.post(
                url.POST("/users/{user}/membership", { params: { path: { user: user.id } } }),
                {},
                {
                    preserveScroll: true,
                    onSuccess: (page) =>
                        showInvitationLink(
                            page.flash,
                            user.email,
                            i18n.t("users:index.anInvitationIsOn", { email: user.email }),
                        ),
                },
            ),
    });
}

export default function UsersRemoved(props: PageProps) {
    const { t } = useTranslation("users");

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("removed.title")}
                description={t("removed.peopleRemovedFromYour")}
            />

            <UsersTabs current="removed" />

            {props.users.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconUserOff size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed" ta="center">
                            {t("removed.nobodyHasBeenRemoved")}
                        </Text>
                    </Stack>
                </Paper>
            ) : (
                <Paper withBorder radius="sm">
                    <ScrollArea>
                        <Table verticalSpacing="sm" horizontalSpacing="md" highlightOnHover>
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>{t("removed.name")}</Table.Th>
                                    <Table.Th>{t("removed.removed")}</Table.Th>
                                    <Table.Th>{t("removed.comesBackWith")}</Table.Th>
                                    {props.can_reactivate && <Table.Th />}
                                </Table.Tr>
                            </Table.Thead>
                            <Table.Tbody>
                                {props.users.map((user) => (
                                    <Table.Tr key={user.id}>
                                        <Table.Td>
                                            <Text size="sm" fw={500}>
                                                {user.name}{" "}
                                                {user.disabled && (
                                                    <Badge size="xs" color="red" variant="light">
                                                        {t("removed.disabled")}
                                                    </Badge>
                                                )}
                                            </Text>
                                            <Text size="xs" c="dimmed">
                                                {user.email}
                                            </Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm">{formatDate(user.removed_at)}</Text>
                                            {user.removed_by && (
                                                <Text size="xs" c="dimmed">
                                                    {t("removed.by", {
                                                        removedBy: user.removed_by,
                                                    })}
                                                </Text>
                                            )}
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm">
                                                {user.roles_to_restore === 0 &&
                                                user.grants_to_restore === 0
                                                    ? t("removed.noRolesOrPermissions")
                                                    : [
                                                          user.roles_to_restore > 0 &&
                                                              t("removed.roleCount", {
                                                                  count: user.roles_to_restore,
                                                              }),
                                                          user.grants_to_restore > 0 &&
                                                              t("removed.permissionCount", {
                                                                  count: user.grants_to_restore,
                                                              }),
                                                      ]
                                                          .filter(Boolean)
                                                          .join(", ")}
                                            </Text>
                                        </Table.Td>
                                        {props.can_reactivate && (
                                            <Table.Td ta="right">
                                                <Group gap="xs" justify="flex-end" wrap="nowrap">
                                                    <Button
                                                        size="xs"
                                                        variant="default"
                                                        leftSection={<IconHistory size={14} />}
                                                        component={Link}
                                                        href={url.GET("/users/{user}/log", {
                                                            params: { path: { user: user.id } },
                                                        })}
                                                    >
                                                        {t("removed.log")}
                                                    </Button>
                                                    <Button
                                                        size="xs"
                                                        variant="light"
                                                        leftSection={<IconUserCheck size={14} />}
                                                        disabled={user.invited}
                                                        onClick={() => reactivate(user)}
                                                    >
                                                        {user.invited
                                                            ? t("removed.invited")
                                                            : t("removed.reactivate2")}
                                                    </Button>
                                                </Group>
                                            </Table.Td>
                                        )}
                                    </Table.Tr>
                                ))}
                            </Table.Tbody>
                        </Table>
                    </ScrollArea>
                </Paper>
            )}
        </Stack>
    );
}
