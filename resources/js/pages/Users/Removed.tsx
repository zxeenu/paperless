import { Link, router } from "@inertiajs/react";
import { Badge, Button, Group, Paper, ScrollArea, Stack, Table, Text } from "@mantine/core";
import { modals } from "@mantine/modals";
import { IconHistory, IconUserCheck, IconUserOff } from "@tabler/icons-react";
import PageHeader from "@/components/PageHeader";
import UsersTabs from "@/components/UsersTabs";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["RemovedUsersPageProps"];
type RemovedUser = PageProps["users"][number];

function plural(count: number, one: string, many: string) {
    return `${count} ${count === 1 ? one : many}`;
}

function whatComesBack(user: RemovedUser) {
    const restored = [
        user.roles_to_restore > 0 && plural(user.roles_to_restore, "role", "roles"),
        user.grants_to_restore > 0 &&
            plural(user.grants_to_restore, "direct permission", "direct permissions"),
    ].filter(Boolean);

    return restored.length > 0
        ? `Their ${restored.join(" and ")} switch back on, as they were when removed.`
        : "They had no roles or direct permissions when removed, so they come back with none.";
}

function reactivate(user: RemovedUser) {
    modals.openConfirmModal({
        title: `Reactivate ${user.name}?`,
        children: (
            <Stack gap="xs">
                <Text size="sm">
                    {user.name} becomes a member again and can sign in here. {whatComesBack(user)}
                </Text>
                <Text size="sm" c="dimmed">
                    Groups, and folders shared with them, aren't restored: add those again if they
                    need them.
                </Text>
                {user.disabled && (
                    <Text size="sm" c="orange">
                        Their account is disabled, so they can't sign in until the platform enables
                        it.
                    </Text>
                )}
            </Stack>
        ),
        labels: { confirm: "Reactivate", cancel: "Cancel" },
        onConfirm: () => router.post(`/users/${user.id}/membership`, {}, { preserveScroll: true }),
    });
}

export default function UsersRemoved(props: PageProps) {
    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="People removed from your organization, who can be let back in."
            />

            <UsersTabs current="removed" />

            {props.users.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconUserOff size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed" ta="center">
                            Nobody has been removed from the organization.
                        </Text>
                    </Stack>
                </Paper>
            ) : (
                <Paper withBorder radius="sm">
                    <ScrollArea>
                        <Table verticalSpacing="sm" horizontalSpacing="md" highlightOnHover>
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>Name</Table.Th>
                                    <Table.Th>Removed</Table.Th>
                                    <Table.Th>Comes back with</Table.Th>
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
                                                        Disabled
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
                                                    by {user.removed_by}
                                                </Text>
                                            )}
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm">
                                                {user.roles_to_restore === 0 &&
                                                user.grants_to_restore === 0
                                                    ? "No roles or permissions"
                                                    : [
                                                          user.roles_to_restore > 0 &&
                                                              plural(
                                                                  user.roles_to_restore,
                                                                  "role",
                                                                  "roles",
                                                              ),
                                                          user.grants_to_restore > 0 &&
                                                              plural(
                                                                  user.grants_to_restore,
                                                                  "permission",
                                                                  "permissions",
                                                              ),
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
                                                        href={`/users/${user.id}/log`}
                                                    >
                                                        Log
                                                    </Button>
                                                    <Button
                                                        size="xs"
                                                        variant="light"
                                                        leftSection={<IconUserCheck size={14} />}
                                                        onClick={() => reactivate(user)}
                                                    >
                                                        Reactivate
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
