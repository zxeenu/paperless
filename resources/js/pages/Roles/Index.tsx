import { router, useForm } from "@inertiajs/react";
import {
    Badge,
    Button,
    Checkbox,
    Group,
    Modal,
    Paper,
    ScrollArea,
    Stack,
    Switch,
    Table,
    Text,
    Textarea,
    TextInput,
    Tooltip,
} from "@mantine/core";
import { modals } from "@mantine/modals";
import {
    IconBan,
    IconCircleCheck,
    IconCopy,
    IconLock,
    IconLockOpen,
    IconPencil,
    IconPlus,
    IconShieldLock,
    IconTrash,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import PageHeader from "@/components/PageHeader";
import { PermissionBadge, PermissionLabel } from "@/components/PermissionLabel";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["RolesPageProps"];
type Role = PageProps["roles"][number];
type PermissionOption = PageProps["permissions"][number];

function RoleForm({
    role,
    permissions,
    onDone,
}: {
    role: Role | null;
    permissions: PermissionOption[];
    onDone: () => void;
}) {
    const form = useForm({
        name: role?.name ?? "",
        description: role?.description ?? "",
        permissions: role?.permissions ?? [],
        active: role?.active ?? true,
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: onDone };

        if (role) form.patch(`/roles/${role.id}`, options);
        else form.post("/roles", options);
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
                <Textarea
                    label="Description"
                    autosize
                    minRows={2}
                    value={form.data.description}
                    onChange={(event) => form.setData("description", event.currentTarget.value)}
                    error={form.errors.description}
                />
                <Checkbox.Group
                    label="Permissions"
                    description="Everyone holding the role gets these."
                    value={form.data.permissions}
                    onChange={(value) => form.setData("permissions", value as Role["permissions"])}
                    error={form.errors.permissions}
                >
                    <Stack gap="xs" mt="xs">
                        {permissions.map((permission) => (
                            <Checkbox
                                key={permission.name}
                                value={permission.name}
                                label={<PermissionLabel permission={permission} />}
                                description={permission.description}
                            />
                        ))}
                    </Stack>
                </Checkbox.Group>
                {role && (
                    <Switch
                        label="Active"
                        description="A deactivated role grants nothing, but its holders keep it for when it's reactivated."
                        checked={form.data.active}
                        onChange={(event) => form.setData("active", event.currentTarget.checked)}
                    />
                )}
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {role ? "Save role" : "Create role"}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function setActive(role: Role, active: boolean) {
    router.patch(
        `/roles/${role.id}`,
        { name: role.name, description: role.description, permissions: role.permissions, active },
        { preserveScroll: true },
    );
}

function duplicateRole(role: Role) {
    modals.openConfirmModal({
        title: `Duplicate the ${role.name} role?`,
        children: `This creates a new role called “Copy of ${role.name}” with the same permissions. Nobody holds it until you assign it.`,
        labels: { confirm: "Duplicate role", cancel: "Cancel" },
        onConfirm: () => router.post(`/roles/${role.id}/copies`, {}, { preserveScroll: true }),
    });
}

function deactivateRole(role: Role) {
    modals.openConfirmModal({
        title: `Deactivate the ${role.name} role?`,
        children:
            role.member_count > 0
                ? `${role.member_count === 1 ? "The 1 person holding it loses" : `The ${role.member_count} people holding it lose`} its permissions until it's reactivated. They keep the role, so reactivating it gives the permissions back.`
                : "It grants nothing until it's reactivated.",
        labels: { confirm: "Deactivate role", cancel: "Cancel" },
        confirmProps: { color: "red" },
        onConfirm: () => setActive(role, false),
    });
}

function deleteRole(role: Role) {
    modals.openConfirmModal({
        title: `Delete the ${role.name} role?`,
        children: `Everyone holding it loses its permissions. This can't be undone; deactivate it instead if you might need it again.`,
        labels: { confirm: "Delete role", cancel: "Cancel" },
        confirmProps: { color: "red" },
        onConfirm: () => router.delete(`/roles/${role.id}`, { preserveScroll: true }),
    });
}

export default function RolesIndex(props: PageProps) {
    const [editing, setEditing] = useState<Role | "new" | null>(null);
    const options = new Map(props.permissions.map((permission) => [permission.name, permission]));

    const sections: ActionSection<Role>[] = [
        {
            actions: [
                {
                    key: "edit",
                    label: "Edit",
                    icon: <IconPencil size={16} />,
                    hidden: (role) => role.protected,
                    run: (role) => setEditing(role),
                },
                {
                    key: "duplicate",
                    label: "Duplicate",
                    icon: <IconCopy size={16} />,
                    run: duplicateRole,
                },
                {
                    key: "deactivate",
                    label: "Deactivate",
                    icon: <IconBan size={16} />,
                    hidden: (role) => role.protected || !role.active,
                    run: deactivateRole,
                },
                {
                    key: "reactivate",
                    label: "Reactivate",
                    icon: <IconCircleCheck size={16} />,
                    hidden: (role) => role.protected || role.active,
                    run: (role) => setActive(role, true),
                },
            ],
        },
        {
            label: "Platform admin",
            hidden: () => !props.can_protect,
            actions: [
                {
                    key: "protect",
                    label: "Protect",
                    icon: <IconLock size={16} />,
                    hidden: (role) => role.protected,
                    disabled: (role) => !role.active && "Reactivate it first",
                    run: (role) =>
                        router.post(`/roles/${role.id}/protection`, {}, { preserveScroll: true }),
                },
                {
                    key: "unprotect",
                    label: "Remove protection",
                    icon: <IconLockOpen size={16} />,
                    hidden: (role) => !role.protected,
                    run: (role) =>
                        router.delete(`/roles/${role.id}/protection`, { preserveScroll: true }),
                },
            ],
        },
        {
            hidden: (role) => !props.can_delete || role.protected,
            actions: [
                {
                    key: "delete",
                    label: "Delete",
                    icon: <IconTrash size={16} />,
                    color: "red",
                    run: deleteRole,
                },
            ],
        },
    ];

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Roles bundle permissions; assign them to people from the Users page."
                actions={
                    <Button
                        size="sm"
                        leftSection={<IconPlus size={16} />}
                        onClick={() => setEditing("new")}
                    >
                        New role
                    </Button>
                }
            />

            <Paper withBorder radius="sm">
                <ScrollArea>
                    <Table verticalSpacing="sm" horizontalSpacing="md" miw={640}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>Role</Table.Th>
                                <Table.Th>Permissions</Table.Th>
                                <Table.Th>Holders</Table.Th>
                                <Table.Th>Status</Table.Th>
                                <Table.Th />
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {props.roles.map((role) => (
                                <Table.Tr key={role.id}>
                                    <Table.Td>
                                        <Group gap={6} wrap="nowrap">
                                            <Text size="sm" fw={500}>
                                                {role.name}
                                            </Text>
                                            {role.protected && (
                                                <Tooltip label="Protected: can't be changed, deactivated or deleted, and always keeps at least one holder">
                                                    <IconLock
                                                        size={14}
                                                        color="gray"
                                                        aria-label="Protected"
                                                    />
                                                </Tooltip>
                                            )}
                                        </Group>
                                        {role.description && (
                                            <Text size="xs" c="dimmed" lineClamp={2}>
                                                {role.description}
                                            </Text>
                                        )}
                                    </Table.Td>
                                    <Table.Td>
                                        <Group gap={4}>
                                            {role.permissions.length === 0 ? (
                                                <Text size="sm" c="dimmed">
                                                    None
                                                </Text>
                                            ) : (
                                                role.permissions.map((name) => {
                                                    const option = options.get(name);
                                                    return option ? (
                                                        <PermissionBadge
                                                            key={name}
                                                            permission={option}
                                                        />
                                                    ) : (
                                                        <Badge
                                                            key={name}
                                                            variant="light"
                                                            color="gray"
                                                            tt="none"
                                                        >
                                                            {name}
                                                        </Badge>
                                                    );
                                                })
                                            )}
                                        </Group>
                                    </Table.Td>
                                    <Table.Td>
                                        <Text size="sm">{role.member_count}</Text>
                                    </Table.Td>
                                    <Table.Td>
                                        {role.active ? (
                                            <Badge
                                                color="green"
                                                variant="light"
                                                leftSection={<IconCircleCheck size={12} />}
                                            >
                                                Active
                                            </Badge>
                                        ) : (
                                            <Badge
                                                color="gray"
                                                variant="light"
                                                leftSection={<IconBan size={12} />}
                                            >
                                                Deactivated
                                            </Badge>
                                        )}
                                    </Table.Td>
                                    <Table.Td>
                                        <Group justify="flex-end">
                                            <ActionMenu item={role} sections={sections} />
                                        </Group>
                                    </Table.Td>
                                </Table.Tr>
                            ))}
                        </Table.Tbody>
                    </Table>
                </ScrollArea>
                {props.roles.length === 0 && (
                    <Stack align="center" py="xl" gap="xs">
                        <IconShieldLock size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed">
                            No roles yet.
                        </Text>
                    </Stack>
                )}
            </Paper>

            <Modal
                opened={editing !== null}
                onClose={() => setEditing(null)}
                title={editing === "new" ? "New role" : `Edit ${editing?.name ?? "role"}`}
                size="lg"
            >
                {editing !== null && (
                    <RoleForm
                        key={editing === "new" ? "new" : editing.id}
                        role={editing === "new" ? null : editing}
                        permissions={props.permissions}
                        onDone={() => setEditing(null)}
                    />
                )}
            </Modal>
        </Stack>
    );
}
