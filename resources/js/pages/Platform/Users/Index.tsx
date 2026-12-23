import { Link, router } from "@inertiajs/react";
import {
    Anchor,
    Badge,
    EmptyState,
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
import { IconBan, IconSearch, IconShieldStar, IconUsers } from "@tabler/icons-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import ListFooter from "@/components/ListFooter";
import PageHeader from "@/components/PageHeader";
import { useSearchField } from "@/hooks/use-search-field";
import { formatDate } from "@/lib/format";
import { url, visitFiltered } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformUsersPageProps"];

export default function PlatformUsersIndex(props: PageProps) {
    const { t } = useTranslation("platform");

    const { filters } = props;
    const search = useSearchField(filters.search, (term) => visit({ search: term }));

    function visit(next: { search?: string; tenant_id?: string | null; page?: number }) {
        visitFiltered(url.GET("/platform/users"), {
            search: (next.search ?? search.value).trim(),
            tenant_id: next.tenant_id === undefined ? filters.tenant_id : next.tenant_id,
            page: next.page,
        });
    }

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("index.allUsersTitle")}
                description={t("index.everyoneOnThePlatform")}
            />

            <Group justify="flex-end">
                <Select
                    placeholder={t("index.allOrganizations")}
                    data={props.tenant_options.map((tenant) => ({
                        value: tenant.id,
                        label: tenant.name,
                    }))}
                    value={filters.tenant_id ?? null}
                    onChange={(value) => visit({ tenant_id: value })}
                    clearable
                    searchable
                    w={{ base: "100%", sm: 220 }}
                    aria-label={t("index.filterByOrganization")}
                />
                <TextInput
                    placeholder={t("index.searchByNameOr")}
                    leftSection={<IconSearch size={16} />}
                    {...search}
                    w={{ base: "100%", sm: 280 }}
                    aria-label={t("index.searchUsers")}
                />
            </Group>

            <Paper withBorder radius="sm">
                {props.users.length === 0 ? (
                    <EmptyState
                        py="xl"
                        px="md"
                        icon={<IconUsers size={32} stroke={1.5} />}
                        description={
                            filters.search || filters.tenant_id
                                ? t("index.noUsersMatchThese")
                                : t("index.noUsersYet")
                        }
                    />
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
                                    <Table.Th>{t("index.user")}</Table.Th>
                                    <Table.Th>{t("index.organizations2")}</Table.Th>
                                    <Table.Th>{t("index.joined")}</Table.Th>
                                </Table.Tr>
                            </Table.Thead>
                            <Table.Tbody>
                                {props.users.map((user) => (
                                    <Table.Tr key={user.id}>
                                        <Table.Td>
                                            <Group gap={6} wrap="nowrap">
                                                <Anchor
                                                    component={Link}
                                                    href={url.GET("/platform/users/{user}", {
                                                        params: { path: { user: user.id } },
                                                    })}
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
                                                        {t("index.platformAdmin")}
                                                    </Badge>
                                                )}
                                                {user.disabled && (
                                                    <Badge
                                                        size="xs"
                                                        variant="light"
                                                        color="red"
                                                        leftSection={<IconBan size={10} />}
                                                    >
                                                        {t("index.disabled")}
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
                                                    : t("index.none")}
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

            <ListFooter
                label={t("index.userCount", { count: props.total })}
                page={props.current_page}
                lastPage={props.last_page}
                onChange={(page) => visit({ page })}
                always
            />
        </Stack>
    );
}
