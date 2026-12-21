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

type PageProps = components["schemas"]["ImpersonationLogsPageProps"];

export default function OrganizationImpersonationLogs(props: PageProps) {
    const { t } = useTranslation("organization");

    const { filters } = props;
    const [search, setSearch] = useState(filters.search);

    function applyFilters(next: { person?: string | null; search?: string; page?: number }) {
        const person = next.person === undefined ? filters.person : next.person;
        const term = (next.search ?? search).trim();

        router.get(
            url.GET("/organization/impersonation-logs"),
            {
                ...(person ? { person } : {}),
                ...(term ? { search: term } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    const searchLater = useDebouncedCallback((term: string) => applyFilters({ search: term }), 300);
    const filtered = Boolean(filters.person || filters.search);

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("impersonationLogs.title")}
                description={t("impersonationLogs.everyRequestMadeIn")}
            />

            <Group justify="flex-end" gap="sm">
                <Select
                    placeholder={t("impersonationLogs.everyone")}
                    data={props.people.map((person) => ({ value: person.id, label: person.name }))}
                    value={filters.person ?? null}
                    onChange={(person) => applyFilters({ person })}
                    searchable
                    clearable
                    w={{ base: "100%", sm: 220 }}
                    aria-label={t("impersonationLogs.person")}
                />
                <TextInput
                    placeholder={t("impersonationLogs.searchByPath")}
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => {
                        setSearch(event.currentTarget.value);
                        searchLater(event.currentTarget.value);
                    }}
                    w={{ base: "100%", sm: 260 }}
                    aria-label={t("impersonationLogs.searchLogs")}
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
                                ? t("impersonationLogs.noRequestsMatch")
                                : t("impersonationLogs.nobodyHasImpersonatedAnyone")
                        }
                    />
                </Paper>
            ) : (
                <ImpersonationLogTable logs={props.logs} />
            )}

            {props.last_page > 1 && (
                <Group justify="space-between">
                    <Text size="sm" c="dimmed">
                        {t("impersonationLogs.requests", { count: props.total })}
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
