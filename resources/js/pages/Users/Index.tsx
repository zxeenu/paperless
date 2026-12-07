import { router } from "@inertiajs/react";
import {
    Avatar,
    Badge,
    Box,
    Button,
    Group,
    Pagination,
    Paper,
    ScrollArea,
    Stack,
    Table,
    Text,
    TextInput,
    Tooltip,
} from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import { modals } from "@mantine/modals";
import { IconSearch, IconUserShare, IconUsers } from "@tabler/icons-react";
import { useState } from "react";
import PageHeader from "@/components/PageHeader";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UsersPageProps"];
type User = PageProps["users"][number];

function initials(name: string) {
    return name
        .split(/\s+/)
        .map((part) => part[0])
        .slice(0, 2)
        .join("")
        .toUpperCase();
}

function impersonate(user: User) {
    modals.openConfirmModal({
        title: `Impersonate ${user.name}?`,
        children: `You'll see Paperless as ${user.name} does, and anything you do is done as them. Switch back from the banner at the top of the page.`,
        labels: { confirm: "Impersonate", cancel: "Cancel" },
        confirmProps: { color: "orange" },
        onConfirm: () => router.post(`/users/${user.id}/impersonation`),
    });
}

function ImpersonateButton({ user }: { user: User }) {
    const { impersonator_name: impersonator } = useSharedPageProps();

    const reason = user.is_you
        ? "This is you"
        : impersonator
          ? "Switch back before impersonating someone else"
          : null;

    const button = (
        <Button
            size="xs"
            variant="light"
            color="orange"
            leftSection={<IconUserShare size={14} />}
            disabled={Boolean(reason)}
            onClick={() => impersonate(user)}
        >
            Impersonate
        </Button>
    );

    if (!reason) return button;

    return (
        <Tooltip label={reason}>
            {/* A disabled button gets no pointer events, so the tooltip needs a wrapper. */}
            <span>{button}</span>
        </Tooltip>
    );
}

function RoleBadges({ user }: { user: User }) {
    return (
        <Group gap={4}>
            <Badge variant="light" color="gray" tt="capitalize">
                {user.role}
            </Badge>
            {user.platform_admin && (
                <Badge variant="light" color="violet">
                    Platform admin
                </Badge>
            )}
        </Group>
    );
}

function Identity({ user }: { user: User }) {
    return (
        <Group gap="sm" wrap="nowrap" style={{ minWidth: 0 }}>
            <Avatar size="md" radius="xl" color="initials" name={user.name}>
                {initials(user.name)}
            </Avatar>
            <Box style={{ minWidth: 0 }}>
                <Text size="sm" fw={500} lineClamp={1}>
                    {user.name}
                    {user.is_you && (
                        <Text span size="xs" c="dimmed">
                            {" "}
                            (you)
                        </Text>
                    )}
                </Text>
                <Text size="xs" c="dimmed" lineClamp={1}>
                    {user.email}
                </Text>
            </Box>
        </Group>
    );
}

export default function UsersIndex(props: PageProps) {
    const { filters } = props;
    const [search, setSearch] = useState(filters.search);

    function visit(next: { search?: string; page?: number }) {
        const term = (next.search ?? search).trim();

        router.get(
            "/users",
            {
                ...(term ? { search: term } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    const searchLater = useDebouncedCallback((term: string) => visit({ search: term }), 300);

    return (
        <Stack gap="lg">
            <PageHeader title={props.title} description="Everyone in your organization." />

            <Group justify="flex-end">
                <TextInput
                    placeholder="Search by name or email"
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => {
                        setSearch(event.currentTarget.value);
                        searchLater(event.currentTarget.value);
                    }}
                    w={{ base: "100%", sm: 280 }}
                    aria-label="Search users"
                />
            </Group>

            {props.users.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconUsers size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed" ta="center">
                            {filters.search ? "No users match your search." : "No users yet."}
                        </Text>
                    </Stack>
                </Paper>
            ) : (
                <>
                    <Paper withBorder radius="sm" visibleFrom="sm">
                        <ScrollArea>
                            <Table
                                highlightOnHover
                                verticalSpacing="sm"
                                horizontalSpacing="md"
                                miw={700}
                            >
                                <Table.Thead>
                                    <Table.Tr>
                                        <Table.Th>User</Table.Th>
                                        <Table.Th>Role</Table.Th>
                                        <Table.Th>Joined</Table.Th>
                                        <Table.Th />
                                    </Table.Tr>
                                </Table.Thead>
                                <Table.Tbody>
                                    {props.users.map((user) => (
                                        <Table.Tr key={user.id}>
                                            <Table.Td>
                                                <Identity user={user} />
                                            </Table.Td>
                                            <Table.Td>
                                                <RoleBadges user={user} />
                                            </Table.Td>
                                            <Table.Td>
                                                <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                                    {formatDate(user.joined_at)}
                                                </Text>
                                            </Table.Td>
                                            <Table.Td>
                                                <Group justify="flex-end">
                                                    <ImpersonateButton user={user} />
                                                </Group>
                                            </Table.Td>
                                        </Table.Tr>
                                    ))}
                                </Table.Tbody>
                            </Table>
                        </ScrollArea>
                    </Paper>

                    <Stack gap="xs" hiddenFrom="sm">
                        {props.users.map((user) => (
                            <Paper key={user.id} withBorder radius="sm" p="sm">
                                <Stack gap="sm">
                                    <Identity user={user} />
                                    <Group justify="space-between">
                                        <RoleBadges user={user} />
                                        <ImpersonateButton user={user} />
                                    </Group>
                                    <Text size="xs" c="dimmed">
                                        Joined {formatDate(user.joined_at)}
                                    </Text>
                                </Stack>
                            </Paper>
                        ))}
                    </Stack>
                </>
            )}

            <Group justify="space-between" align="center">
                <Text size="xs" c="dimmed">
                    {props.total} user{props.total === 1 ? "" : "s"}
                </Text>
                <Pagination
                    size="sm"
                    value={props.current_page}
                    total={props.last_page}
                    onChange={(page) => visit({ page })}
                    disabled={props.last_page <= 1}
                />
            </Group>
        </Stack>
    );
}
