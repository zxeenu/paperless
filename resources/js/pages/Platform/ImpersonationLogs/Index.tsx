import { router } from "@inertiajs/react";
import {
    EmptyState,
    Group,
    Pagination,
    Paper,
    Select,
    Stack,
    Text,
    TextInput,
} from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import { IconSearch, IconUserShare } from "@tabler/icons-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import ImpersonationLogTable from "@/components/ImpersonationLogTable";
import PageHeader from "@/components/PageHeader";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformImpersonationLogsPageProps"];
type Filters = {
    person?: string | null;
    tenant_id?: string | null;
    search?: string;
    page?: number;
};

export default function PlatformImpersonationLogs(props: PageProps) {
    const { t } = useTranslation("platform");

    const { filters } = props;
    const [search, setSearch] = useState(filters.search);

    function applyFilters(next: Filters) {
        const person = next.person === undefined ? filters.person : next.person;
        const tenantId = next.tenant_id === undefined ? filters.tenant_id : next.tenant_id;
        const term = (next.search ?? search).trim();

        router.get(
            url.GET("/platform/impersonation-logs"),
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
                title={t("index.impersonationLogsTitle")}
                description={t("index.everyRequestMadeWhile")}
            />

            <Group justify="flex-end" gap="sm">
                <Select
                    placeholder={t("index.everyOrganization")}
                    data={props.tenant_options.map((tenant) => ({
                        value: tenant.id,
                        label: tenant.name,
                    }))}
                    value={filters.tenant_id ?? null}
                    onChange={(tenant_id) => applyFilters({ tenant_id, person: null })}
                    searchable
                    clearable
                    w={{ base: "100%", sm: 220 }}
                    aria-label={t("index.organization")}
                />
                <Select
                    placeholder={t("index.everyone")}
                    data={props.people.map((person) => ({ value: person.id, label: person.name }))}
                    value={filters.person ?? null}
                    onChange={(person) => applyFilters({ person })}
                    searchable
                    clearable
                    w={{ base: "100%", sm: 220 }}
                    aria-label={t("index.person")}
                />
                <TextInput
                    placeholder={t("index.searchByPath")}
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => {
                        setSearch(event.currentTarget.value);
                        searchLater(event.currentTarget.value);
                    }}
                    w={{ base: "100%", sm: 260 }}
                    aria-label={t("index.searchLogs")}
                />
            </Group>

            {props.logs.length === 0 ? (
                <Paper withBorder radius="sm">
                    <EmptyState
                        py="xl"
                        px="md"
                        icon={<IconUserShare size={32} stroke={1.5} />}
                        title={
                            filtered
                                ? t("index.noRequestsMatch")
                                : t("index.nobodyHasImpersonatedAnyone")
                        }
                    />
                </Paper>
            ) : (
                <ImpersonationLogTable
                    logs={props.logs}
                    extraColumn={{
                        label: t("index.organization"),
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
                                    {t("index.platform")}
                                </Text>
                            ),
                    }}
                />
            )}

            {props.last_page > 1 && (
                <Group justify="space-between">
                    <Text size="sm" c="dimmed">
                        {t("index.requests", { count: props.total })}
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
