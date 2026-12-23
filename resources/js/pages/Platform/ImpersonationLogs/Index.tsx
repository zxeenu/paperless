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
import { IconSearch, IconUserShare } from "@tabler/icons-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import ImpersonationLogTable from "@/components/ImpersonationLogTable";
import ListFooter from "@/components/ListFooter";
import PageHeader from "@/components/PageHeader";
import { useSearchField } from "@/hooks/use-search-field";
import { url, visitFiltered } from "@/lib/url";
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
    const search = useSearchField(filters.search, (term) => applyFilters({ search: term }));

    function applyFilters(next: Filters) {
        const person = next.person === undefined ? filters.person : next.person;
        const tenantId = next.tenant_id === undefined ? filters.tenant_id : next.tenant_id;

        visitFiltered(url.GET("/platform/impersonation-logs"), {
            tenant_id: tenantId,
            person,
            search: (next.search ?? search.value).trim(),
            page: next.page,
        });
    }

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
                    {...search}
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

            <ListFooter
                label={t("index.requests", { count: props.total })}
                page={props.current_page}
                lastPage={props.last_page}
                onChange={(page) => applyFilters({ page })}
            />
        </Stack>
    );
}
