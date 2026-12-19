import { Link, router, useForm } from "@inertiajs/react";
import {
    Avatar,
    Badge,
    Box,
    Button,
    Group,
    Modal,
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
import {
    IconBell,
    IconHistory,
    IconMailForward,
    IconMailOff,
    IconSearch,
    IconShieldLock,
    IconUserMinus,
    IconUserPlus,
    IconUserShare,
    IconUsers,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import PageHeader from "@/components/PageHeader";
import { PasswordLink } from "@/components/PasswordLink";
import RemoveMemberModal from "@/components/RemoveMemberModal";
import UsersTabs from "@/components/UsersTabs";
import i18n from "@/i18n";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UsersPageProps"];
type User = PageProps["users"][number];
type Invitation = PageProps["invitations"][number];

const INVITATION_LINK_NOTE = i18n.t("users:index.itWorksOnceFor");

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
        title: i18n.t("users:index.impersonate", { name: user.name }),
        children: i18n.t("users:index.youLlSeePaperless", { name: user.name }),
        labels: {
            confirm: i18n.t("users:index.impersonate2"),
            cancel: i18n.t("users:index.cancel"),
        },
        confirmProps: { color: "orange" },
        onConfirm: () =>
            router.post(
                url.POST("/users/{user}/impersonation", { params: { path: { user: user.id } } }),
            ),
    });
}

function ImpersonateButton({ user }: { user: User }) {
    const { t } = useTranslation("users");

    const reason = user.impersonation_refusal;

    const button = (
        <Button
            size="xs"
            variant="light"
            color="orange"
            leftSection={<IconUserShare size={14} />}
            disabled={Boolean(reason)}
            onClick={() => impersonate(user)}
        >
            {t("index.impersonate2")}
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

function AccessButton({ user }: { user: User }) {
    const { t } = useTranslation("users");

    return (
        <Button
            component={Link}
            href={url.GET("/users/{user}/access", { params: { path: { user: user.id } } })}
            size="xs"
            variant="default"
            leftSection={<IconShieldLock size={14} />}
        >
            {t("index.access")}
        </Button>
    );
}

function AddUserForm({ onDone }: { onDone: () => void }) {
    const { t } = useTranslation("users");

    const form = useForm({ email: "" });
    const [invitationLink, setInvitationLink] = useState<string | null>(null);

    function submit(event: FormEvent) {
        event.preventDefault();

        form.post(url.POST("/users"), {
            preserveScroll: true,
            onSuccess: (page) => {
                // Only a new email is invited; someone who already has an account just joins.
                const link = page.flash.invitation_link;
                if (typeof link === "string") setInvitationLink(link);
                else onDone();
            },
        });
    }

    if (invitationLink) {
        return (
            <PasswordLink
                message={t("index.anInvitationIsOn", { email: form.data.email.trim() })}
                link={invitationLink}
                note={INVITATION_LINK_NOTE}
                onDone={onDone}
            />
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label={t("index.email")}
                    type="email"
                    required
                    data-autofocus
                    description={t("index.theyLlGetAn")}
                    value={form.data.email}
                    onChange={(event) => form.setData("email", event.currentTarget.value)}
                    error={form.errors.email}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("index.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {t("index.addUser")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function resendInvitation(invitation: Invitation) {
    router.post(
        url.POST("/user-creation-requests/{user_creation_request}/email", {
            params: { path: { user_creation_request: invitation.id } },
        }),
        {},
        {
            preserveScroll: true,
            onSuccess: (page) => {
                const link = page.flash.invitation_link;
                if (typeof link !== "string") return;

                const id = modals.open({
                    title: i18n.t("users:index.invitationFor", { email: invitation.email }),
                    children: (
                        <PasswordLink
                            message={i18n.t("users:index.itSOnIts")}
                            link={link}
                            note={INVITATION_LINK_NOTE}
                            onDone={() => modals.close(id)}
                        />
                    ),
                });
            },
        },
    );
}

function revokeInvitation(invitation: Invitation) {
    modals.openConfirmModal({
        title: i18n.t("users:index.revokeTheInvitationTo", { email: invitation.email }),
        children: i18n.t("users:index.itsLinkStopsWorking"),
        labels: { confirm: i18n.t("users:index.revoke"), cancel: i18n.t("users:index.cancel") },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(
                url.DELETE("/user-creation-requests/{user_creation_request}", {
                    params: { path: { user_creation_request: invitation.id } },
                }),
                { preserveScroll: true },
            ),
    });
}

function Invitations({ invitations }: { invitations: Invitation[] }) {
    const { t } = useTranslation("users");

    if (invitations.length === 0) return null;

    return (
        <Paper withBorder radius="sm" p="md">
            <Stack gap="sm">
                <Text fw={500} size="sm">
                    {t("index.invitedNotYetJoined")}
                </Text>
                {invitations.map((invitation) => (
                    <Group key={invitation.id} justify="space-between" wrap="wrap" gap="xs">
                        <Stack gap={0}>
                            <Text size="sm">{invitation.email}</Text>
                            <Text size="xs" c="dimmed">
                                {t("index.invitedLinkWorksUntil", {
                                    invitedAt: formatDate(invitation.invited_at),
                                    expiresAt: formatDate(invitation.expires_at),
                                })}
                            </Text>
                        </Stack>
                        <Group gap="xs">
                            <Button
                                size="xs"
                                variant="default"
                                leftSection={<IconMailForward size={14} />}
                                onClick={() => resendInvitation(invitation)}
                            >
                                {t("index.resend")}
                            </Button>
                            <Button
                                size="xs"
                                variant="subtle"
                                color="red"
                                leftSection={<IconMailOff size={14} />}
                                onClick={() => revokeInvitation(invitation)}
                            >
                                {t("index.revoke")}
                            </Button>
                        </Group>
                    </Group>
                ))}
            </Stack>
        </Paper>
    );
}

function RoleBadges({ user }: { user: User }) {
    const { t } = useTranslation("users");

    return (
        <Group gap={4}>
            <Badge variant="light" color="gray" tt="capitalize">
                {user.role}
            </Badge>
            {user.platform_admin && (
                <Badge variant="light" color="violet">
                    {t("index.platformAdmin")}
                </Badge>
            )}
        </Group>
    );
}

function Identity({ user }: { user: User }) {
    const { t } = useTranslation("users");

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
                            {t("index.you")}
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
    const { t } = useTranslation("users");

    const { filters } = props;
    const [search, setSearch] = useState(filters.search);
    const [adding, setAdding] = useState(false);
    const [removing, setRemoving] = useState<User | null>(null);

    const sections: ActionSection<User>[] = [
        {
            hidden: () => !props.can_manage_users,
            actions: [
                {
                    key: "log",
                    label: t("index.viewLog"),
                    icon: <IconHistory size={16} />,
                    run: (user) =>
                        router.get(
                            url.GET("/users/{user}/log", { params: { path: { user: user.id } } }),
                        ),
                },
            ],
        },
        {
            hidden: () => !props.can_view_notifications,
            actions: [
                {
                    key: "notifications",
                    label: t("index.viewNotifications"),
                    icon: <IconBell size={16} />,
                    run: (user) =>
                        router.get(url.GET("/organization/notifications"), { user_id: user.id }),
                },
            ],
        },
        {
            actions: [
                {
                    key: "remove",
                    label: t("index.removeFromOrganization"),
                    icon: <IconUserMinus size={16} />,
                    color: "red",
                    disabled: (user) =>
                        user.is_you
                            ? t("index.thisIsYou")
                            : user.platform_admin
                              ? t("index.platformAdminsAreRemoved")
                              : false,
                    run: setRemoving,
                },
            ],
        },
    ];

    function visit(next: { search?: string; page?: number }) {
        const term = (next.search ?? search).trim();

        router.get(
            url.GET("/users"),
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
            <PageHeader
                title={t("index.title")}
                description={t("index.everyoneInYourOrganization")}
                actions={
                    props.can_manage_users && (
                        <Button
                            size="sm"
                            leftSection={<IconUserPlus size={16} />}
                            onClick={() => setAdding(true)}
                        >
                            {t("index.addUser")}
                        </Button>
                    )
                }
            />

            <Group justify="space-between" align="flex-end">
                <UsersTabs current="members" />
                <TextInput
                    placeholder={t("index.searchByNameOr")}
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => {
                        setSearch(event.currentTarget.value);
                        searchLater(event.currentTarget.value);
                    }}
                    w={{ base: "100%", sm: 280 }}
                    aria-label={t("index.searchUsers")}
                />
            </Group>

            <Invitations invitations={props.invitations} />

            {props.users.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconUsers size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed" ta="center">
                            {filters.search ? t("index.noUsersMatchYour") : t("index.noUsersYet")}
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
                                        <Table.Th>{t("index.user")}</Table.Th>
                                        <Table.Th>{t("index.role")}</Table.Th>
                                        <Table.Th>{t("index.joined")}</Table.Th>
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
                                                <Group justify="flex-end" gap="xs" wrap="nowrap">
                                                    {props.can_manage_access && (
                                                        <AccessButton user={user} />
                                                    )}
                                                    {props.can_impersonate && (
                                                        <ImpersonateButton user={user} />
                                                    )}
                                                    {props.can_manage_users && (
                                                        <ActionMenu
                                                            item={user}
                                                            sections={sections}
                                                        />
                                                    )}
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
                                        <Group gap="xs">
                                            {props.can_manage_access && (
                                                <AccessButton user={user} />
                                            )}
                                            {props.can_impersonate && (
                                                <ImpersonateButton user={user} />
                                            )}
                                            {props.can_manage_users && (
                                                <ActionMenu item={user} sections={sections} />
                                            )}
                                        </Group>
                                    </Group>
                                    <Text size="xs" c="dimmed">
                                        {t("index.joined2", {
                                            joinedAt: formatDate(user.joined_at),
                                        })}
                                    </Text>
                                </Stack>
                            </Paper>
                        ))}
                    </Stack>
                </>
            )}

            <Group justify="space-between" align="center">
                <Text size="xs" c="dimmed">
                    {t("count", { count: props.total })}
                </Text>
                <Pagination
                    size="sm"
                    value={props.current_page}
                    total={props.last_page}
                    onChange={(page) => visit({ page })}
                    disabled={props.last_page <= 1}
                />
            </Group>

            <Modal opened={adding} onClose={() => setAdding(false)} title={t("index.addUser")}>
                <AddUserForm onDone={() => setAdding(false)} />
            </Modal>

            <RemoveMemberModal member={removing} onClose={() => setRemoving(null)} />
        </Stack>
    );
}
