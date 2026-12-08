import { router } from "@inertiajs/react";
import { Group, Pagination, Paper, Select, Stack, Text, TextInput } from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import { IconSearch, IconUserShare } from "@tabler/icons-react";
import { useState } from "react";
import ImpersonationLogTable from "@/components/ImpersonationLogTable";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformImpersonationLogsPageProps"];
type Filters = {
    person?: string | null;
    tenant_id?: string | null;
    search?: string;
    page?: number;
};

export default function PlatformImpersonationLogs(props: PageProps) {
    const { filters } = props;
    const [search, setSearch] = useState(filters.search);

    function applyFilters(next: Filters) {
        const person = next.person === undefined ? filters.person : next.person;
        const tenantId = next.tenant_id === undefined ? filters.tenant_id : next.tenant_id;
        const term = (next.search ?? search).trim();

        router.get(
            "/platform/impersonation-logs",
            {
                ...(tenantId ? { tenant_id: tenantId } : {}),
                ...(person ? { person } : {}),
                ...(term ? { search: term } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    const searchLater = useDebouncedCallback((term: string) => applyFilters({ search: term }), 300);
    const filtered = Boolean(filters.person || filters.tenant_id || filters.search);

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Every request made while impersonating, in every organization."
            />

            <Group justify="flex-end" gap="sm">
                <Select
                    placeholder="Every organization"
                    data={props.tenant_options.map((tenant) => ({
                        value: tenant.id,
                        label: tenant.name,
                    }))}
                    value={filters.tenant_id ?? null}
                    onChange={(tenant_id) => applyFilters({ tenant_id, person: null })}
                    searchable
                    clearable
                    w={{ base: "100%", sm: 220 }}
                    aria-label="Organization"
                />
                <Select
                    placeholder="Everyone"
                    data={props.people.map((person) => ({ value: person.id, label: person.name }))}
                    value={filters.person ?? null}
                    onChange={(person) => applyFilters({ person })}
                    searchable
                    clearable
                    w={{ base: "100%", sm: 220 }}
                    aria-label="Person"
                />
                <TextInput
                    placeholder="Search by path"
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => {
                        setSearch(event.currentTarget.value);
                        searchLater(event.currentTarget.value);
                    }}
                    w={{ base: "100%", sm: 260 }}
                    aria-label="Search logs"
                />
            </Group>

            {props.logs.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconUserShare size={32} stroke={1.5} color="gray" />
                        <Text size="sm" fw={500}>
                            {filtered ? "No requests match" : "Nobody has impersonated anyone yet"}
                        </Text>
                    </Stack>
                </Paper>
            ) : (
                <ImpersonationLogTable
                    logs={props.logs}
                    extraColumn={{
                        label: "Organization",
                        render: (log) =>
                            log.tenant ? (
                                <Stack gap={0}>
                                    <Text size="sm" fw={500} lineClamp={1}>
                                        {log.tenant.name}
                                    </Text>
                                    <Text size="xs" c="dimmed" lineClamp={1}>
                                        {log.tenant.domain}
                                    </Text>
                                </Stack>
                            ) : (
                                <Text size="sm" c="dimmed">
                                    Platform
                                </Text>
                            ),
                    }}
                />
            )}

            {props.last_page > 1 && (
                <Group justify="space-between">
                    <Text size="sm" c="dimmed">
                        {props.total} requests
                    </Text>
                    <Pagination
                        total={props.last_page}
                        value={props.current_page}
                        onChange={(page) => applyFilters({ page })}
                    />
                </Group>
            )}
        </Stack>
    );
}
