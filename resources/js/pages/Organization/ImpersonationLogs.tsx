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

type PageProps = components["schemas"]["ImpersonationLogsPageProps"];

export default function OrganizationImpersonationLogs(props: PageProps) {
    const { t } = useTranslation("organization");

    const { filters } = props;
    const search = useSearchField(filters.search, (term) => applyFilters({ search: term }));

    function applyFilters(next: { person?: string | null; search?: string; page?: number }) {
        const person = next.person === undefined ? filters.person : next.person;

        visitFiltered(url.GET("/organization/impersonation-logs"), {
            person,
            search: (next.search ?? search.value).trim(),
            page: next.page,
        });
    }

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
                    {...search}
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

            <ListFooter
                label={t("impersonationLogs.requests", { count: props.total })}
                page={props.current_page}
                lastPage={props.last_page}
                onChange={(page) => applyFilters({ page })}
            />
        </Stack>
    );
}
