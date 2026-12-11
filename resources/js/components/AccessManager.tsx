import { router, useForm } from "@inertiajs/react";
import {
    Badge,
    Button,
    Group,
    Modal,
    Paper,
    ScrollArea,
    Select,
    Stack,
    Table,
    Text,
    Title,
} from "@mantine/core";
import { DateTimePicker } from "@mantine/dates";
import { modals } from "@mantine/modals";
import {
    IconBan,
    IconCalendarTime,
    IconCircleCheck,
    IconPlus,
    IconShieldLock,
    IconTrash,
} from "@tabler/icons-react";
import dayjs from "dayjs";
import timezonePlugin from "dayjs/plugin/timezone";
import utc from "dayjs/plugin/utc";
import { type FormEvent, type ReactNode, useState } from "react";
import AccessStatusBadge from "@/components/AccessStatusBadge";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import { PermissionBadge, TwoFactorBadge } from "@/components/PermissionLabel";
import { formatDate, getDisplayTimeZone } from "@/lib/format";
import type { components } from "@/types/api";

type TenantAccess = components["schemas"]["TenantAccess"];
type RoleAssignment = TenantAccess["roles"][number];
type PermissionAssignment = TenantAccess["permissions"][number];

/** Where the manager sends its changes, which differs between a tenant and the platform. */
export type AccessRoutes = {
    assignRole: string;
    grantPermission: string;
    roleAssignment: (id: string) => string;
    permissionAssignment: (id: string) => string;
    /** Sent along with new roles and grants, such as the tenant on the platform. */
    extra?: Record<string, string>;
};

type Context = {
    access: TenantAccess;
    routes: AccessRoutes;
};

/** Either kind of access, with the URL that changes it. */
type Grant = {
    id: string;
    url: string;
    name: string;
    status: RoleAssignment["status"];
    expires_at?: string | null;
};

const PICKER_FORMAT = "YYYY-MM-DD HH:mm:ss";

dayjs.extend(utc);
dayjs.extend(timezonePlugin);

/**
 * The picker works in "YYYY-MM-DD HH:mm:ss" read in the person's timezone, as every time in the
 * app is; the server takes RFC 3339.
 */
function toServerTime(value: string | null): string | null {
    return value ? dayjs.tz(value, PICKER_FORMAT, getDisplayTimeZone()).toISOString() : null;
}

function toPickerTime(value: string | null | undefined): string | null {
    return value ? dayjs(value).tz(getDisplayTimeZone()).format(PICKER_FORMAT) : null;
}

function ExpiryPicker({
    value,
    onChange,
    error,
}: {
    value: string | null;
    onChange: (value: string | null) => void;
    error?: string;
}) {
    return (
        <DateTimePicker
            label="Expires"
            description={`In ${getDisplayTimeZone()} time. Leave empty to keep it until it's deactivated.`}
            placeholder="Never"
            clearable
            minDate={new Date()}
            valueFormat="DD MMM YYYY HH:mm"
            leftSection={<IconCalendarTime size={16} />}
            value={value}
            onChange={onChange}
            error={error}
        />
    );
}

/** For a role or permission whose holders must sign in with two-factor. */
function TwoFactorNote({ setUp }: { setUp: boolean }) {
    return (
        <Group gap={6} wrap="nowrap" align="flex-start">
            <TwoFactorBadge />
            <Text size="xs" c={setUp ? "orange" : "dimmed"}>
                {setUp
                    ? "They don't have two-factor sign-in yet, so they'll be asked to set it up before they can carry on."
                    : "Holders must sign in with two-factor. They won't need to set anything up."}
            </Text>
        </Group>
    );
}

function AssignRoleForm({ context, onDone }: { context: Context; onDone: () => void }) {
    const form = useForm({ role_id: "", expires_at: null as string | null });
    const held = new Set(context.access.roles.map((assignment) => assignment.role_id));

    function submit(event: FormEvent) {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            ...context.routes.extra,
            expires_at: toServerTime(data.expires_at),
        }));
        form.post(context.routes.assignRole, {
            preserveScroll: true,
            onSuccess: onDone,
        });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Select
                    label="Role"
                    required
                    searchable
                    data={context.access.role_options
                        .filter((role) => !held.has(role.id))
                        .map((role) => ({
                            value: role.id,
                            label: role.active ? role.name : `${role.name} (deactivated)`,
                        }))}
                    value={form.data.role_id || null}
                    onChange={(value) => form.setData("role_id", value ?? "")}
                    error={form.errors.role_id}
                    nothingFoundMessage="They already have every role."
                />
                {context.access.role_options.find((role) => role.id === form.data.role_id)
                    ?.requires_two_factor && (
                    <TwoFactorNote setUp={context.access.would_set_up_two_factor} />
                )}
                <ExpiryPicker
                    value={form.data.expires_at}
                    onChange={(value) => form.setData("expires_at", value)}
                    error={form.errors.expires_at}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        Assign role
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function GrantPermissionForm({ context, onDone }: { context: Context; onDone: () => void }) {
    const form = useForm({ permission: "", expires_at: null as string | null });
    const held = new Set(context.access.permissions.map((grant) => grant.permission));
    const chosen = context.access.permission_options.find(
        (option) => option.name === form.data.permission,
    );

    function submit(event: FormEvent) {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            ...context.routes.extra,
            expires_at: toServerTime(data.expires_at),
        }));
        form.post(context.routes.grantPermission, {
            preserveScroll: true,
            onSuccess: onDone,
        });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Select
                    label="Permission"
                    required
                    data={context.access.permission_options
                        .filter((permission) => !held.has(permission.name))
                        .map((permission) => ({ value: permission.name, label: permission.label }))}
                    value={form.data.permission || null}
                    onChange={(value) => form.setData("permission", value ?? "")}
                    error={form.errors.permission}
                    nothingFoundMessage="They already have every permission directly."
                />
                {chosen && (
                    <Stack gap={4}>
                        <Text size="xs" c="dimmed">
                            {chosen.description}
                        </Text>
                        {chosen.requires_two_factor && (
                            <TwoFactorNote setUp={context.access.would_set_up_two_factor} />
                        )}
                    </Stack>
                )}
                <ExpiryPicker
                    value={form.data.expires_at}
                    onChange={(value) => form.setData("expires_at", value)}
                    error={form.errors.expires_at}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        Grant permission
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function ExpiryForm({ grant, onDone }: { grant: Grant; onDone: () => void }) {
    const form = useForm({
        expires_at: toPickerTime(grant.expires_at),
        active: grant.status !== "deactivated",
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.transform((data) => ({ ...data, expires_at: toServerTime(data.expires_at) }));
        form.patch(grant.url, { preserveScroll: true, onSuccess: onDone });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <ExpiryPicker
                    value={form.data.expires_at}
                    onChange={(value) => form.setData("expires_at", value)}
                    error={form.errors.expires_at}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        Save expiry
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function setActive(grant: Grant, active: boolean) {
    router.patch(
        grant.url,
        { expires_at: grant.expires_at ?? null, active },
        { preserveScroll: true },
    );
}

function deleteGrant(grant: Grant) {
    modals.openConfirmModal({
        title: `Delete ${grant.name}?`,
        children: "This can't be undone; deactivate it instead to keep a record.",
        labels: { confirm: "Delete", cancel: "Cancel" },
        confirmProps: { color: "red" },
        onConfirm: () => router.delete(grant.url, { preserveScroll: true }),
    });
}

function GrantTable({
    title,
    action,
    empty,
    grants,
    sections,
    describe,
}: {
    title: string;
    action: ReactNode;
    empty: string;
    grants: (Grant & { since: string })[];
    sections: ActionSection<Grant>[];
    describe?: (grant: Grant) => ReactNode;
}) {
    return (
        <Paper withBorder radius="sm" p="md">
            <Group justify="space-between" mb="sm">
                <Title order={4}>{title}</Title>
                {action}
            </Group>
            {grants.length === 0 ? (
                <Text size="sm" c="dimmed" py="sm">
                    {empty}
                </Text>
            ) : (
                <ScrollArea>
                    <Table verticalSpacing="sm" miw={520}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>Name</Table.Th>
                                <Table.Th>Status</Table.Th>
                                <Table.Th>Since</Table.Th>
                                <Table.Th />
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {grants.map((grant) => (
                                <Table.Tr key={grant.id}>
                                    <Table.Td>
                                        <Text size="sm" fw={500}>
                                            {grant.name}
                                        </Text>
                                        {describe?.(grant)}
                                    </Table.Td>
                                    <Table.Td>
                                        <AccessStatusBadge
                                            status={grant.status}
                                            expiresAt={grant.expires_at}
                                        />
                                    </Table.Td>
                                    <Table.Td>
                                        <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                            {formatDate(grant.since)}
                                        </Text>
                                    </Table.Td>
                                    <Table.Td>
                                        <Group justify="flex-end">
                                            <ActionMenu item={grant} sections={sections} />
                                        </Group>
                                    </Table.Td>
                                </Table.Tr>
                            ))}
                        </Table.Tbody>
                    </Table>
                </ScrollArea>
            )}
        </Paper>
    );
}

type Dialog = { kind: "role" } | { kind: "permission" } | { kind: "expiry"; grant: Grant } | null;

export default function AccessManager({
    userName,
    access,
    canDelete,
    routes,
}: {
    userName: string;
    access: TenantAccess;
    canDelete: boolean;
    routes: AccessRoutes;
}) {
    const [dialog, setDialog] = useState<Dialog>(null);
    const context = { access, routes };
    const close = () => setDialog(null);
    const options = new Map(
        access.permission_options.map((permission) => [permission.name, permission]),
    );

    const roles = access.roles.map((assignment: RoleAssignment) => ({
        id: assignment.id,
        url: routes.roleAssignment(assignment.id),
        name: assignment.role_name,
        status: assignment.status,
        expires_at: assignment.expires_at,
        since: assignment.assigned_at,
        role_active: assignment.role_active,
    }));
    const permissions = access.permissions.map((grant: PermissionAssignment) => ({
        id: grant.id,
        url: routes.permissionAssignment(grant.id),
        name: grant.label,
        status: grant.status,
        expires_at: grant.expires_at,
        since: grant.granted_at,
    }));
    const inactiveRoles = new Set(roles.filter((role) => !role.role_active).map((role) => role.id));

    const sections: ActionSection<Grant>[] = [
        {
            actions: [
                {
                    key: "expiry",
                    label: "Change expiry",
                    icon: <IconCalendarTime size={16} />,
                    run: (grant) => setDialog({ kind: "expiry", grant }),
                },
                {
                    key: "deactivate",
                    label: "Deactivate",
                    icon: <IconBan size={16} />,
                    hidden: (grant) => grant.status === "deactivated",
                    run: (grant) => setActive(grant, false),
                },
                {
                    key: "reactivate",
                    label: "Reactivate",
                    icon: <IconCircleCheck size={16} />,
                    hidden: (grant) => grant.status !== "deactivated",
                    disabled: (grant) =>
                        grant.status === "deactivated" &&
                        grant.expires_at &&
                        dayjs(grant.expires_at).isBefore(dayjs())
                            ? "Its expiry has passed; change the expiry first."
                            : false,
                    run: (grant) => setActive(grant, true),
                },
            ],
        },
        {
            hidden: () => !canDelete,
            actions: [
                {
                    key: "delete",
                    label: "Delete",
                    icon: <IconTrash size={16} />,
                    color: "red",
                    run: deleteGrant,
                },
            ],
        },
    ];

    return (
        <Stack gap="lg">
            <Paper withBorder radius="sm" p="md">
                <Text size="sm" fw={500} mb="xs">
                    What {userName} can do right now
                </Text>
                <Group gap={4}>
                    {access.held.length === 0 ? (
                        <Text size="sm" c="dimmed">
                            Nothing beyond what every member can do.
                        </Text>
                    ) : (
                        access.held.map((name) => {
                            const permission = options.get(name);

                            return permission ? (
                                <PermissionBadge key={name} permission={permission} />
                            ) : (
                                <Badge key={name} variant="light" color="gray" tt="none">
                                    {name}
                                </Badge>
                            );
                        })
                    )}
                </Group>
            </Paper>

            <GrantTable
                title="Roles"
                empty="No roles assigned."
                grants={roles}
                sections={sections}
                describe={(grant) =>
                    inactiveRoles.has(grant.id) && (
                        <Text size="xs" c="dimmed">
                            The role itself is deactivated, so it grants nothing.
                        </Text>
                    )
                }
                action={
                    <Button
                        size="xs"
                        variant="light"
                        leftSection={<IconShieldLock size={14} />}
                        onClick={() => setDialog({ kind: "role" })}
                    >
                        Assign role
                    </Button>
                }
            />

            <GrantTable
                title="Direct permissions"
                empty="No permissions granted directly."
                grants={permissions}
                sections={sections}
                action={
                    <Button
                        size="xs"
                        variant="light"
                        leftSection={<IconPlus size={14} />}
                        onClick={() => setDialog({ kind: "permission" })}
                    >
                        Grant permission
                    </Button>
                }
            />

            <Modal
                opened={dialog !== null}
                onClose={close}
                title={
                    dialog?.kind === "role"
                        ? "Assign a role"
                        : dialog?.kind === "permission"
                          ? "Grant a permission"
                          : `Expiry for ${dialog?.grant.name ?? ""}`
                }
            >
                {dialog?.kind === "role" && <AssignRoleForm context={context} onDone={close} />}
                {dialog?.kind === "permission" && (
                    <GrantPermissionForm context={context} onDone={close} />
                )}
                {dialog?.kind === "expiry" && <ExpiryForm grant={dialog.grant} onDone={close} />}
            </Modal>
        </Stack>
    );
}
