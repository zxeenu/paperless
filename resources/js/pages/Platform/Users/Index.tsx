import { Link, router } from "@inertiajs/react";
import {
    Anchor,
    Badge,
    Group,
    Pagination,
    Paper,
    ScrollArea,
    Select,
    Stack,
    Table,
    Text,
    TextInput,
} from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import { IconBan, IconSearch, IconShieldStar, IconUsers } from "@tabler/icons-react";
import { useState } from "react";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformUsersPageProps"];

export default function PlatformUsersIndex(props: PageProps) {
    const { filters } = props;
    const [search, setSearch] = useState(filters.search);

    function visit(next: { search?: string; tenant_id?: string | null; page?: number }) {
        const term = (next.search ?? search).trim();
        const tenantId = next.tenant_id === undefined ? filters.tenant_id : next.tenant_id;

        router.get(
            "/platform/users",
            {
                ...(term ? { search: term } : {}),
                ...(tenantId ? { tenant_id: tenantId } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    const searchLater = useDebouncedCallback((term: string) => visit({ search: term }), 300);

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Everyone on the platform, across every organization."
            />

            <Group justify="flex-end">
                <Select
                    placeholder="All organizations"
                    data={props.tenant_options.map((tenant) => ({
                        value: tenant.id,
                        label: tenant.name,
                    }))}
                    value={filters.tenant_id ?? null}
                    onChange={(value) => visit({ tenant_id: value })}
                    clearable
                    searchable
                    w={{ base: "100%", sm: 220 }}
                    aria-label="Filter by organization"
                />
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

            <Paper withBorder radius="sm">
                {props.users.length === 0 ? (
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconUsers size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed" ta="center">
                            {filters.search || filters.tenant_id
                                ? "No users match these filters."
                                : "No users yet."}
                        </Text>
                    </Stack>
                ) : (
                    <ScrollArea>
                        <Table
                            highlightOnHover
                            verticalSpacing="sm"
                            horizontalSpacing="md"
                            miw={640}
                        >
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>User</Table.Th>
                                    <Table.Th>Organizations</Table.Th>
                                    <Table.Th>Joined</Table.Th>
                                </Table.Tr>
                            </Table.Thead>
                            <Table.Tbody>
                                {props.users.map((user) => (
                                    <Table.Tr key={user.id}>
                                        <Table.Td>
                                            <Group gap={6} wrap="nowrap">
                                                <Anchor
                                                    component={Link}
                                                    href={`/platform/users/${user.id}`}
                                                    size="sm"
                                                    fw={500}
                                                >
                                                    {user.name}
                                                </Anchor>
                                                {user.platform_admin && (
                                                    <Badge
                                                        size="xs"
                                                        variant="light"
                                                        leftSection={<IconShieldStar size={10} />}
                                                    >
                                                        Platform admin
                                                    </Badge>
                                                )}
                                                {user.disabled && (
                                                    <Badge
                                                        size="xs"
                                                        variant="light"
                                                        color="red"
                                                        leftSection={<IconBan size={10} />}
                                                    >
                                                        Disabled
                                                    </Badge>
                                                )}
                                            </Group>
                                            <Text size="xs" c="dimmed">
                                                {user.email}
                                            </Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <Text
                                                size="sm"
                                                c={user.tenants.length ? undefined : "dimmed"}
                                            >
                                                {user.tenants.length
                                                    ? user.tenants.join(", ")
                                                    : "None"}
                                            </Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                                {formatDate(user.created_at)}
                                            </Text>
                                        </Table.Td>
                                    </Table.Tr>
                                ))}
                            </Table.Tbody>
                        </Table>
                    </ScrollArea>
                )}
            </Paper>

            <Group justify="space-between" align="center">
                <Text size="xs" c="dimmed">
                    {props.total} user{props.total === 1 ? "" : "s"}
                </Text>
                <Pagination
                    value={props.current_page}
                    total={props.last_page}
                    onChange={(page) => visit({ page })}
                    disabled={props.last_page <= 1}
                    size="sm"
                />
            </Group>
        </Stack>
    );
}
