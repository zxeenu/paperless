import { Link, router, useForm } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Badge,
    Button,
    Group,
    Paper,
    Select,
    Stack,
    Switch,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { modals } from "@mantine/modals";
import {
    IconArrowLeft,
    IconBan,
    IconBell,
    IconBuilding,
    IconHistory,
    IconKey,
    IconLink,
    IconShieldOff,
    IconShieldStar,
    IconUserMinus,
    IconUserShare,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import AccessManager from "@/components/AccessManager";
import PageHeader from "@/components/PageHeader";
import { createPasswordLink, showPasswordLink } from "@/components/PasswordLink";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformUserPageProps"];
type User = PageProps["user"];
type Membership = PageProps["memberships"][number];

function waitingOn(count: number) {
    return count === 1 ? "1 running workflow" : `${count} running workflows`;
}

function DetailsForm({ user, memberships }: { user: User; memberships: Membership[] }) {
    const waiting = memberships.filter((membership) => membership.pending_signatures > 0);

    const form = useForm({
        name: user.name,
        email: user.email,
        platform_admin: user.platform_admin,
        disabled: Boolean(user.disabled_at),
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.patch(`/platform/users/${user.id}`, { preserveScroll: true });
    }

    return (
        <Paper withBorder radius="sm" p="md">
            <Title order={4} mb="sm">
                Details
            </Title>
            <form onSubmit={submit}>
                <Stack gap="md">
                    <Group grow align="flex-start">
                        <TextInput
                            label="Name"
                            required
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
                    </Group>
                    <Switch
                        label="Platform admin"
                        description="Can manage every organization's users from here, and holds every organization's Admin role once permissions are seeded."
                        checked={form.data.platform_admin}
                        disabled={user.is_you}
                        onChange={(event) =>
                            form.setData("platform_admin", event.currentTarget.checked)
                        }
                        error={form.errors.platform_admin}
                    />
                    <Switch
                        label="Disabled"
                        description="Blocks signing in and ends their current sessions."
                        color="red"
                        checked={form.data.disabled}
                        disabled={user.is_you}
                        onChange={(event) => form.setData("disabled", event.currentTarget.checked)}
                        error={form.errors.disabled}
                    />
                    {form.data.disabled && !user.disabled_at && waiting.length > 0 && (
                        <Alert color="orange" title={`${user.name} still has to sign`}>
                            <Stack gap={4}>
                                {waiting.map((membership) => (
                                    <Text key={membership.id} size="sm">
                                        {waitingOn(membership.pending_signatures)} in{" "}
                                        {membership.tenant.name}
                                    </Text>
                                ))}
                                <Text size="sm">
                                    Once disabled, these wait on them until someone in the
                                    organization changes their signatories. Each organization sees
                                    them as an alert.
                                </Text>
                            </Stack>
                        </Alert>
                    )}
                    <Group justify="flex-end">
                        <Button type="submit" loading={form.processing} disabled={!form.isDirty}>
                            Save details
                        </Button>
                    </Group>
                </Stack>
            </form>
        </Paper>
    );
}

function sendPasswordReset(user: User) {
    modals.openConfirmModal({
        title: `Send ${user.name} a password reset link?`,
        children: `We'll email ${user.email} a link to choose a new password. Their current password keeps working until they do.`,
        labels: { confirm: "Send link", cancel: "Cancel" },
        onConfirm: () =>
            router.post(
                `/platform/users/${user.id}/password-reset`,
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
        onConfirm: () =>
            router.delete(`/platform/users/${user.id}/two-factor`, { preserveScroll: true }),
    });
}

function impersonate(user: User, membership: Membership) {
    modals.openConfirmModal({
        title: `Impersonate ${user.name} in ${membership.tenant.name}?`,
        children: `You'll be taken to ${membership.tenant.domain} and signed in as ${user.name}. Stopping brings you back here.`,
        labels: { confirm: "Impersonate", cancel: "Cancel" },
        confirmProps: { color: "orange" },
        onConfirm: () =>
            router.post(`/platform/users/${user.id}/impersonation`, {
                tenant_id: membership.tenant.id,
            }),
    });
}

function removeMembership(user: User, membership: Membership) {
    modals.openConfirmModal({
        title: `Remove ${user.name} from ${membership.tenant.name}?`,
        children: (
            <Stack gap="sm">
                <Text size="sm">
                    They won't be able to open the organization's pages. Their roles there are kept,
                    in case they're added back.
                </Text>
                {membership.pending_signatures > 0 && (
                    <Alert color="orange">
                        They still have to sign {waitingOn(membership.pending_signatures)} there,
                        which will wait on them until someone in the organization changes their
                        signatories. Removing them from its Users page lets its admins choose
                        replacements first.
                    </Alert>
                )}
            </Stack>
        ),
        labels: { confirm: "Remove", cancel: "Cancel" },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(`/platform/memberships/${membership.id}`, { preserveScroll: true }),
    });
}

function MembershipCard({ props, membership }: { props: PageProps; membership: Membership }) {
    const { user } = props;

    return (
        <Paper withBorder radius="sm" p="md">
            <Group justify="space-between" mb="md" wrap="nowrap">
                <div>
                    <Group gap={6}>
                        <IconBuilding size={18} stroke={1.5} />
                        <Title order={4}>{membership.tenant.name}</Title>
                    </Group>
                    <Text size="xs" c="dimmed">
                        {membership.tenant.domain} · member since {formatDate(membership.joined_at)}
                    </Text>
                </div>
                <Group gap="xs" wrap="nowrap">
                    <Button
                        size="xs"
                        variant="light"
                        leftSection={<IconBell size={14} />}
                        onClick={() =>
                            router.get("/platform/notifications", {
                                tenant_id: membership.tenant.id,
                                user_id: user.id,
                            })
                        }
                    >
                        Notifications
                    </Button>
                    {!user.is_you && !user.disabled_at && (
                        <Button
                            size="xs"
                            variant="light"
                            color="orange"
                            leftSection={<IconUserShare size={14} />}
                            onClick={() => impersonate(user, membership)}
                        >
                            Impersonate
                        </Button>
                    )}
                    <Button
                        size="xs"
                        variant="subtle"
                        color="red"
                        leftSection={<IconUserMinus size={14} />}
                        onClick={() => removeMembership(user, membership)}
                    >
                        Remove
                    </Button>
                </Group>
            </Group>

            <AccessManager
                userName={user.name}
                access={membership.access}
                canDelete
                routes={{
                    assignRole: `/platform/users/${user.id}/role-assignments`,
                    grantPermission: `/platform/users/${user.id}/permission-assignments`,
                    roleAssignment: (id) => `/platform/role-assignments/${id}`,
                    permissionAssignment: (id) => `/platform/permission-assignments/${id}`,
                    extra: { tenant_id: membership.tenant.id },
                }}
            />
        </Paper>
    );
}

function AddMembership({ props }: { props: PageProps }) {
    const [tenantId, setTenantId] = useState<string | null>(null);
    const form = useForm({ tenant_id: "" });

    if (props.tenant_options.length === 0) return null;

    function submit(event: FormEvent) {
        event.preventDefault();
        form.transform(() => ({ tenant_id: tenantId ?? "" }));
        form.post(`/platform/users/${props.user.id}/memberships`, {
            preserveScroll: true,
            onSuccess: () => setTenantId(null),
        });
    }

    return (
        <Paper withBorder radius="sm" p="md">
            <form onSubmit={submit}>
                <Group align="flex-end">
                    <Select
                        label="Add to an organization"
                        placeholder="Choose an organization"
                        searchable
                        data={props.tenant_options.map((tenant) => ({
                            value: tenant.id,
                            label: `${tenant.name} (${tenant.domain})`,
                        }))}
                        value={tenantId}
                        onChange={setTenantId}
                        error={form.errors.tenant_id}
                        style={{ flex: 1 }}
                    />
                    <Button type="submit" disabled={!tenantId} loading={form.processing}>
                        Add
                    </Button>
                </Group>
            </form>
        </Paper>
    );
}

export default function PlatformUserShow(props: PageProps) {
    const { user } = props;

    return (
        <Stack gap="lg">
            <Anchor component={Link} href="/platform/users" size="sm">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    All users
                </Group>
            </Anchor>

            <PageHeader
                title={user.name}
                description={user.email}
                actions={
                    <Group gap="xs">
                        <Button
                            size="sm"
                            variant="default"
                            leftSection={<IconHistory size={16} />}
                            component={Link}
                            href={`/platform/users/${user.id}/log`}
                        >
                            Log
                        </Button>
                        <Button
                            size="sm"
                            variant="default"
                            leftSection={<IconLink size={16} />}
                            onClick={() =>
                                createPasswordLink(
                                    `/platform/users/${user.id}/password-reset-link`,
                                    user,
                                )
                            }
                        >
                            Create reset link
                        </Button>
                        <Button
                            size="sm"
                            variant="default"
                            leftSection={<IconKey size={16} />}
                            onClick={() => sendPasswordReset(user)}
                        >
                            Send password reset
                        </Button>
                        {user.two_factor && !user.is_you && !user.platform_admin && (
                            <Button
                                size="sm"
                                variant="default"
                                color="red"
                                leftSection={<IconShieldOff size={16} />}
                                onClick={() => resetTwoFactor(user)}
                            >
                                Reset two-factor
                            </Button>
                        )}
                    </Group>
                }
            />

            <Group gap="xs">
                {user.platform_admin && (
                    <Badge variant="light" leftSection={<IconShieldStar size={12} />}>
                        Platform admin
                    </Badge>
                )}
                {user.disabled_at && (
                    <Badge variant="light" color="red" leftSection={<IconBan size={12} />}>
                        Disabled since {formatDate(user.disabled_at)}
                    </Badge>
                )}
            </Group>

            <DetailsForm
                key={`${user.id}-${user.email}-${user.disabled_at}`}
                user={user}
                memberships={props.memberships}
            />

            <Title order={3}>Organizations</Title>

            {props.memberships.length === 0 && (
                <Text size="sm" c="dimmed">
                    They don't belong to any organization yet.
                </Text>
            )}

            {props.memberships.map((membership) => (
                <MembershipCard key={membership.id} props={props} membership={membership} />
            ))}

            <AddMembership props={props} />
        </Stack>
    );
}
