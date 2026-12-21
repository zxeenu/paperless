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
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection, rowProps } from "@/components/ActionMenu";
import { EnglishText } from "@/components/EnglishText";
import PageHeader from "@/components/PageHeader";
import { PermissionBadge, PermissionLabel } from "@/components/PermissionLabel";
import i18n from "@/i18n";
import { url } from "@/lib/url";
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
    const { t } = useTranslation("roles");

    const form = useForm({
        name: role?.name ?? "",
        description: role?.description ?? "",
        permissions: role?.permissions ?? [],
        active: role?.active ?? true,
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: onDone };

        if (role)
            form.patch(
                url.PATCH("/roles/{role}", { params: { path: { role: role.id } } }),
                options,
            );
        else form.post(url.POST("/roles"), options);
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label={t("index.name")}
                    required
                    data-autofocus
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <Textarea
                    label={t("index.description")}
                    autosize
                    minRows={2}
                    value={form.data.description}
                    onChange={(event) => form.setData("description", event.currentTarget.value)}
                    error={form.errors.description}
                />
                <Checkbox.Group
                    label={t("index.permissions")}
                    description={t("index.everyoneHoldingTheRole")}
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
                                description={<EnglishText>{permission.description}</EnglishText>}
                            />
                        ))}
                    </Stack>
                </Checkbox.Group>
                {role && (
                    <Switch
                        label={t("index.active")}
                        description={t("index.aDeactivatedRoleGrants")}
                        checked={form.data.active}
                        onChange={(event) => form.setData("active", event.currentTarget.checked)}
                    />
                )}
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("index.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {role ? t("index.saveRole") : t("index.createRole")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function setActive(role: Role, active: boolean) {
    router.patch(
        url.PATCH("/roles/{role}", { params: { path: { role: role.id } } }),
        { name: role.name, description: role.description, permissions: role.permissions, active },
        { preserveScroll: true },
    );
}

function duplicateRole(role: Role) {
    modals.openConfirmModal({
        title: i18n.t("roles:index.duplicateTheRole", { name: role.name }),
        children: i18n.t("roles:index.thisCreatesANew", { name: role.name }),
        labels: {
            confirm: i18n.t("roles:index.duplicateRole"),
            cancel: i18n.t("roles:index.cancel"),
        },
        onConfirm: () =>
            router.post(
                url.POST("/roles/{role}/copies", { params: { path: { role: role.id } } }),
                {},
                { preserveScroll: true },
            ),
    });
}

function deactivateRole(role: Role) {
    modals.openConfirmModal({
        title: i18n.t("roles:index.deactivateTheRole", { name: role.name }),
        children:
            role.member_count > 0
                ? i18n.t("roles:index.holdersLosePermissions", { count: role.member_count })
                : i18n.t("roles:index.itGrantsNothingUntil"),
        labels: {
            confirm: i18n.t("roles:index.deactivateRole"),
            cancel: i18n.t("roles:index.cancel"),
        },
        confirmProps: { color: "red" },
        onConfirm: () => setActive(role, false),
    });
}

function deleteRole(role: Role) {
    modals.openConfirmModal({
        title: i18n.t("roles:index.deleteTheRole", { name: role.name }),
        children: i18n.t("roles:index.everyoneHoldingItLoses"),
        labels: { confirm: i18n.t("roles:index.deleteRole"), cancel: i18n.t("roles:index.cancel") },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(url.DELETE("/roles/{role}", { params: { path: { role: role.id } } }), {
                preserveScroll: true,
            }),
    });
}

export default function RolesIndex(props: PageProps) {
    const { t } = useTranslation("roles");

    const [editing, setEditing] = useState<Role | "new" | null>(null);
    const options = new Map(props.permissions.map((permission) => [permission.name, permission]));

    const sections: ActionSection<Role>[] = [
        {
            actions: [
                {
                    key: "edit",
                    row: true,
                    label: t("index.edit"),
                    icon: <IconPencil size={16} />,
                    hidden: (role) => role.protected,
                    run: (role) => setEditing(role),
                },
                {
                    key: "duplicate",
                    label: t("index.duplicate"),
                    icon: <IconCopy size={16} />,
                    run: duplicateRole,
                },
                {
                    key: "deactivate",
                    label: t("index.deactivate"),
                    icon: <IconBan size={16} />,
                    hidden: (role) => role.protected || !role.active,
                    run: deactivateRole,
                },
                {
                    key: "reactivate",
                    label: t("index.reactivate"),
                    icon: <IconCircleCheck size={16} />,
                    hidden: (role) => role.protected || role.active,
                    run: (role) => setActive(role, true),
                },
            ],
        },
        {
            label: t("index.platformAdmin"),
            menuOnly: true,
            hidden: () => !props.can_protect,
            actions: [
                {
                    key: "protect",
                    label: t("index.protect"),
                    icon: <IconLock size={16} />,
                    hidden: (role) => role.protected,
                    disabled: (role) => !role.active && t("index.reactivateItFirst"),
                    run: (role) =>
                        router.post(
                            url.POST("/roles/{role}/protection", {
                                params: { path: { role: role.id } },
                            }),
                            {},
                            { preserveScroll: true },
                        ),
                },
                {
                    key: "unprotect",
                    label: t("index.removeProtection"),
                    icon: <IconLockOpen size={16} />,
                    hidden: (role) => !role.protected,
                    run: (role) =>
                        router.delete(
                            url.DELETE("/roles/{role}/protection", {
                                params: { path: { role: role.id } },
                            }),
                            { preserveScroll: true },
                        ),
                },
            ],
        },
        {
            hidden: (role) => !props.can_delete || role.protected,
            actions: [
                {
                    key: "delete",
                    label: t("index.delete"),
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
                title={t("index.title")}
                description={t("index.rolesBundlePermissionsAssign")}
                actions={
                    <Button
                        size="sm"
                        leftSection={<IconPlus size={16} />}
                        onClick={() => setEditing("new")}
                    >
                        {t("index.newRole")}
                    </Button>
                }
            />

            <Paper withBorder radius="sm">
                <ScrollArea>
                    <Table verticalSpacing="sm" horizontalSpacing="md" miw={640}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>{t("index.role")}</Table.Th>
                                <Table.Th>{t("index.permissions")}</Table.Th>
                                <Table.Th>{t("index.holders")}</Table.Th>
                                <Table.Th>{t("index.status")}</Table.Th>
                                <Table.Th />
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {props.roles.map((role) => (
                                <Table.Tr key={role.id} {...rowProps(sections, role)}>
                                    <Table.Td>
                                        <Group gap={6} wrap="nowrap">
                                            <Text size="sm" fw={500}>
                                                {role.name}
                                            </Text>
                                            {role.protected && (
                                                <Tooltip label={t("index.protectedCanTBe")}>
                                                    <IconLock
                                                        size={14}
                                                        color="gray"
                                                        aria-label={t("index.protected")}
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
                                        {/* Capped, so a role with many permissions wraps them onto more lines rather than pushing Status off the page. */}
                                        <Group gap={4} maw={440}>
                                            {role.permissions.length === 0 ? (
                                                <Text size="sm" c="dimmed">
                                                    {t("index.none")}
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
                                    <Table.Td style={{ whiteSpace: "nowrap" }}>
                                        {role.active ? (
                                            <Badge
                                                color="green"
                                                variant="light"
                                                leftSection={<IconCircleCheck size={12} />}
                                            >
                                                {t("index.active")}
                                            </Badge>
                                        ) : (
                                            <Badge
                                                color="gray"
                                                variant="light"
                                                leftSection={<IconBan size={12} />}
                                            >
                                                {t("index.deactivated")}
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
                            {t("index.noRolesYet")}
                        </Text>
                    </Stack>
                )}
            </Paper>

            <Modal
                opened={editing !== null}
                onClose={() => setEditing(null)}
                title={
                    editing === "new"
                        ? t("index.newRole")
                        : t("index.editRole", { name: editing?.name ?? "" })
                }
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
