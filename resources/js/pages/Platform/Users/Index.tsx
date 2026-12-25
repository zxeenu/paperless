import { Link } from "@inertiajs/react";
import {
    Anchor,
    Badge,
    EmptyState,
    Group,
    Paper,
    ScrollArea,
    SegmentedControl,
    Select,
    Stack,
    Table,
    Text,
    TextInput,
} from "@mantine/core";
import {
    IconBan,
    IconExternalLink,
    IconHistory,
    IconKey,
    IconLink,
    IconSearch,
    IconShieldStar,
    IconUsers,
} from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection, rowProps } from "@/components/ActionMenu";
import CopyValue from "@/components/CopyValue";
import ListFooter from "@/components/ListFooter";
import PageHeader from "@/components/PageHeader";
import { createPasswordLink, sendPlatformPasswordReset } from "@/components/PasswordLink";
import { useSearchField } from "@/hooks/use-search-field";
import { formatDate } from "@/lib/format";
import { url, visitFiltered } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformUsersPageProps"];
type UserItem = PageProps["users"][number];

export default function PlatformUsersIndex(props: PageProps) {
    const { t } = useTranslation("platform");
    const { t: tCommon } = useTranslation();

    const { filters } = props;
    const showUser = (user: UserItem) =>
        url.GET("/platform/users/{user}", { params: { path: { user: user.id } } });

    const actions: ActionSection<UserItem>[] = [
        {
            actions: [
                {
                    key: "open",
                    label: t("index.open"),
                    icon: <IconExternalLink size={16} />,
                    row: true,
                    href: showUser,
                },
                {
                    key: "log",
                    label: t("show.log"),
                    icon: <IconHistory size={16} />,
                    href: (user) =>
                        url.GET("/platform/users/{user}/log", {
                            params: { path: { user: user.id } },
                        }),
                },
            ],
        },
        {
            actions: [
                {
                    key: "reset-link",
                    label: t("show.createResetLink"),
                    icon: <IconLink size={16} />,
                    run: (user) =>
                        createPasswordLink(
                            url.POST("/platform/users/{user}/password-reset-link", {
                                params: { path: { user: user.id } },
                            }),
                            user,
                        ),
                },
                {
                    key: "send-reset",
                    label: t("show.sendPasswordReset"),
                    icon: <IconKey size={16} />,
                    run: sendPlatformPasswordReset,
                },
            ],
        },
    ];
    const search = useSearchField(filters.search, (term) => visit({ search: term }));

    function visit(next: {
        search?: string;
        tenant_id?: string | null;
        admins?: boolean;
        page?: number;
    }) {
        visitFiltered(url.GET("/platform/users"), {
            search: (next.search ?? search.value).trim(),
            tenant_id: next.tenant_id === undefined ? filters.tenant_id : next.tenant_id,
            admins: next.admins ?? filters.admins,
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
                <SegmentedControl
                    value={filters.admins ? "admins" : "everyone"}
                    onChange={(value) => visit({ admins: value === "admins" })}
                    data={[
                        { value: "everyone", label: t("index.everyone") },
                        { value: "admins", label: t("index.admins") },
                    ]}
                    aria-label={t("index.filterByRole")}
                />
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
                            filters.search || filters.tenant_id || filters.admins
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
                                    <Table.Th w={60} />
                                </Table.Tr>
                            </Table.Thead>
                            <Table.Tbody>
                                {props.users.map((user) => (
                                    <Table.Tr key={user.id} {...rowProps(actions, user)}>
                                        <Table.Td>
                                            <Group gap={6} wrap="nowrap">
                                                <Anchor
                                                    component={Link}
                                                    href={showUser(user)}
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
                                            <Group gap={4} wrap="nowrap">
                                                <Text size="xs" c="dimmed">
                                                    {user.email}
                                                </Text>
                                                <CopyValue
                                                    value={user.email}
                                                    label={tCommon("copy.email")}
                                                />
                                            </Group>
                                        </Table.Td>
                                        <Table.Td>
                                            {user.tenants.length ? (
                                                <Group gap={6}>
                                                    {user.tenants.map((tenant) => (
                                                        <Group
                                                            key={tenant.name}
                                                            gap={4}
                                                            wrap="nowrap"
                                                        >
                                                            <Text size="sm">{tenant.name}</Text>
                                                            {tenant.admin && (
                                                                <Badge
                                                                    size="xs"
                                                                    variant="light"
                                                                    color="teal"
                                                                >
                                                                    {t("index.admin")}
                                                                </Badge>
                                                            )}
                                                        </Group>
                                                    ))}
                                                </Group>
                                            ) : (
                                                <Text size="sm" c="dimmed">
                                                    {t("index.none")}
                                                </Text>
                                            )}
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                                {formatDate(user.created_at)}
                                            </Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <ActionMenu
                                                item={user}
                                                sections={actions}
                                                label={t("index.userActions", { name: user.name })}
                                            />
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
