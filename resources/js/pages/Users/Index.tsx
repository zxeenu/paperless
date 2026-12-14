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
    IconKey,
    IconLink,
    IconMailForward,
    IconMailOff,
    IconPencil,
    IconSearch,
    IconShieldLock,
    IconShieldOff,
    IconUserMinus,
    IconUserPlus,
    IconUserShare,
    IconUsers,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import PageHeader from "@/components/PageHeader";
import { createPasswordLink, PasswordLink, showPasswordLink } from "@/components/PasswordLink";
import RemoveMemberModal from "@/components/RemoveMemberModal";
import UsersTabs from "@/components/UsersTabs";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UsersPageProps"];
type User = PageProps["users"][number];
type Invitation = PageProps["invitations"][number];

const INVITATION_LINK_NOTE =
    "It works once, for 7 days. Anyone with it can join as this email, so send it only to them.";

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

function AccessButton({ user }: { user: User }) {
    return (
        <Button
            component={Link}
            href={`/users/${user.id}/access`}
            size="xs"
            variant="default"
            leftSection={<IconShieldLock size={14} />}
        >
            Access
        </Button>
    );
}

const SHARED_ACCOUNT = "Their account is shared with other organizations; ask a platform admin";

function UserForm({ user, onDone }: { user: User; onDone: () => void }) {
    const form = useForm({ name: user.name, email: user.email });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.patch(`/users/${user.id}`, { preserveScroll: true, onSuccess: onDone });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label="Name"
                    required
                    data-autofocus
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <TextInput
                    label="Email"
                    type="email"
                    required
                    value={form.data.email}
                    onChange={(event) => form.setData("email", event.currentTarget.value)}
                    error={form.errors.email}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        Save
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function AddUserForm({ onDone }: { onDone: () => void }) {
    const form = useForm({ email: "" });
    const [invitationLink, setInvitationLink] = useState<string | null>(null);

    function submit(event: FormEvent) {
        event.preventDefault();

        form.post("/users", {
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
                message={`An invitation is on its way to ${form.data.email.trim()}. They'll give their name and choose a password when they accept. You can also share the link yourself:`}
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
                    label="Email"
                    type="email"
                    required
                    data-autofocus
                    description="They'll get an invitation to give their name and choose a password. If they already have an account, they just join this organization."
                    value={form.data.email}
                    onChange={(event) => form.setData("email", event.currentTarget.value)}
                    error={form.errors.email}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        Add user
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function resendInvitation(invitation: Invitation) {
    router.post(
        `/user-creation-requests/${invitation.id}/email`,
        {},
        {
            preserveScroll: true,
            onSuccess: (page) => {
                const link = page.flash.invitation_link;
                if (typeof link !== "string") return;

                const id = modals.open({
                    title: `Invitation for ${invitation.email}`,
                    children: (
                        <PasswordLink
                            message="It's on its way again, with a new link; the old one no longer works. You can also share it yourself:"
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
        title: `Revoke the invitation to ${invitation.email}?`,
        children: "Its link stops working. You can invite them again later.",
        labels: { confirm: "Revoke", cancel: "Cancel" },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(`/user-creation-requests/${invitation.id}`, { preserveScroll: true }),
    });
}

function Invitations({ invitations }: { invitations: Invitation[] }) {
    if (invitations.length === 0) return null;

    return (
        <Paper withBorder radius="sm" p="md">
            <Stack gap="sm">
                <Text fw={500} size="sm">
                    Invited, not yet joined
                </Text>
                {invitations.map((invitation) => (
                    <Group key={invitation.id} justify="space-between" wrap="wrap" gap="xs">
                        <Stack gap={0}>
                            <Text size="sm">{invitation.email}</Text>
                            <Text size="xs" c="dimmed">
                                Invited {formatDate(invitation.invited_at)}, link works until{" "}
                                {formatDate(invitation.expires_at)}
                            </Text>
                        </Stack>
                        <Group gap="xs">
                            <Button
                                size="xs"
                                variant="default"
                                leftSection={<IconMailForward size={14} />}
                                onClick={() => resendInvitation(invitation)}
                            >
                                Resend
                            </Button>
                            <Button
                                size="xs"
                                variant="subtle"
                                color="red"
                                leftSection={<IconMailOff size={14} />}
                                onClick={() => revokeInvitation(invitation)}
                            >
                                Revoke
                            </Button>
                        </Group>
                    </Group>
                ))}
            </Stack>
        </Paper>
    );
}

function sendPasswordReset(user: User) {
    modals.openConfirmModal({
        title: `Send ${user.name} a password reset link?`,
        children: `They'll get an email at ${user.email} with a link to choose a new password.`,
        labels: { confirm: "Send link", cancel: "Cancel" },
        onConfirm: () =>
            router.post(
                `/users/${user.id}/password-reset`,
                {},
                { preserveScroll: true, onSuccess: (page) => showPasswordLink(page.flash, user) },
            ),
    });
}

function resetTwoFactor(user: User) {
    modals.openConfirmModal({
        title: `Reset ${user.name}'s two-factor sign-in?`,
        children:
            "Only do this once you're sure it's really them asking, outside Paperless. Two-factor sign-in is turned off for them and they're signed out everywhere; they get an email saying so, and set it up again when they next sign in where it's required.",
        labels: { confirm: "Reset", cancel: "Cancel" },
        confirmProps: { color: "red" },
        onConfirm: () => router.delete(`/users/${user.id}/two-factor`, { preserveScroll: true }),
    });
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
    const [editing, setEditing] = useState<User | "new" | null>(null);
    const [removing, setRemoving] = useState<User | null>(null);

    const sections: ActionSection<User>[] = [
        {
            actions: [
                {
                    key: "edit",
                    label: "Edit details",
                    icon: <IconPencil size={16} />,
                    disabled: (user) => (user.can.update ? false : SHARED_ACCOUNT),
                    run: (user) => setEditing(user),
                },
                {
                    key: "password-reset",
                    label: "Send password reset",
                    icon: <IconKey size={16} />,
                    disabled: (user) => (user.can.update ? false : SHARED_ACCOUNT),
                    run: sendPasswordReset,
                },
                {
                    key: "password-reset-link",
                    label: "Create password reset link",
                    icon: <IconLink size={16} />,
                    disabled: (user) => (user.can.update ? false : SHARED_ACCOUNT),
                    run: (user) =>
                        createPasswordLink(`/users/${user.id}/password-reset-link`, user),
                },
                {
                    key: "two-factor-reset",
                    label: "Reset two-factor sign-in",
                    icon: <IconShieldOff size={16} />,
                    hidden: (user) => !user.two_factor,
                    disabled: (user) =>
                        user.is_you
                            ? "Turn your own off under Settings"
                            : user.platform_admin
                              ? "A platform admin's is reset on the server"
                              : user.can.update
                                ? false
                                : SHARED_ACCOUNT,
                    run: resetTwoFactor,
                },
            ],
        },
        {
            hidden: () => !props.can_manage_users,
            actions: [
                {
                    key: "log",
                    label: "View log",
                    icon: <IconHistory size={16} />,
                    run: (user) => router.get(`/users/${user.id}/log`),
                },
            ],
        },
        {
            hidden: () => !props.can_view_notifications,
            actions: [
                {
                    key: "notifications",
                    label: "View notifications",
                    icon: <IconBell size={16} />,
                    run: (user) => router.get("/organization/notifications", { user_id: user.id }),
                },
            ],
        },
        {
            actions: [
                {
                    key: "remove",
                    label: "Remove from organization",
                    icon: <IconUserMinus size={16} />,
                    color: "red",
                    disabled: (user) =>
                        user.is_you
                            ? "This is you"
                            : user.platform_admin
                              ? "Platform admins are removed on the platform"
                              : false,
                    run: setRemoving,
                },
            ],
        },
    ];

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
            <PageHeader
                title={props.title}
                description="Everyone in your organization."
                actions={
                    props.can_manage_users && (
                        <Button
                            size="sm"
                            leftSection={<IconUserPlus size={16} />}
                            onClick={() => setEditing("new")}
                        >
                            Add user
                        </Button>
                    )
                }
            />

            <Group justify="space-between" align="flex-end">
                <UsersTabs current="members" />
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

            <Invitations invitations={props.invitations} />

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

            <Modal
                opened={editing !== null}
                onClose={() => setEditing(null)}
                title={editing === "new" ? "Add user" : `Edit ${editing?.name ?? "user"}`}
            >
                {editing === "new" && <AddUserForm onDone={() => setEditing(null)} />}
                {editing !== null && editing !== "new" && (
                    <UserForm key={editing.id} user={editing} onDone={() => setEditing(null)} />
                )}
            </Modal>

            <RemoveMemberModal member={removing} onClose={() => setRemoving(null)} />
        </Stack>
    );
}
