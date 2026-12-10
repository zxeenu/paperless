import { Link, router, useForm } from "@inertiajs/react";
import {
    Anchor,
    Badge,
    Button,
    Checkbox,
    Divider,
    Drawer,
    Group,
    Image,
    Modal,
    Paper,
    ScrollArea,
    Select,
    Stack,
    Switch,
    Table,
    Text,
    TextInput,
} from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import { modals } from "@mantine/modals";
import {
    IconAdjustments,
    IconBuilding,
    IconCopy,
    IconFlag,
    IconKey,
    IconPencil,
    IconPhoto,
    IconPlus,
    IconSearch,
    IconShieldLock,
    IconTrash,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import ConfigRuleRow from "@/components/ConfigRuleRow";
import LogoForm from "@/components/LogoForm";
import PageHeader from "@/components/PageHeader";
import { PermissionBadge, PermissionLabel } from "@/components/PermissionLabel";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformTenantsPageProps"];
type Tenant = PageProps["tenants"][number];
type PermissionOption = PageProps["permission_options"][number];
type TenantOption = PageProps["tenant_options"][number];

type TenantRole = Tenant["roles"][number];

type Dialog =
    | { kind: "permissions" | "copy" | "details" | "logo"; tenant: Tenant }
    | { kind: "roles" | "features" | "settings"; tenantId: string }
    | { kind: "new" }
    | null;

/** Lowercase letters, digits and dashes, as slugs are stored. */
function slugify(name: string) {
    return name
        .toLowerCase()
        .trim()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-+|-+$/g, "");
}

function TenantForm({
    tenant,
    options,
    onDone,
}: {
    tenant: Tenant | null;
    options: PermissionOption[];
    onDone: () => void;
}) {
    const form = useForm({
        name: tenant?.name ?? "",
        slug: tenant?.slug ?? "",
        domain: tenant?.domain ?? "",
        permissions: options.map((option) => option.name),
        admin_name: "",
        admin_email: "",
    });
    const [slugTouched, setSlugTouched] = useState(tenant !== null);

    function submit(event: FormEvent) {
        event.preventDefault();
        const visit = { preserveScroll: true, onSuccess: onDone };

        if (tenant) {
            form.transform(
                ({ permissions: _, admin_name: _name, admin_email: _email, ...details }) => details,
            );
            form.patch(`/platform/tenants/${tenant.id}`, visit);
        } else {
            // The first admin is optional, so empty fields are left out.
            form.transform(({ admin_name, admin_email, ...details }) => ({
                ...details,
                admin_name: admin_name.trim() || null,
                admin_email: admin_email.trim() || null,
            }));
            form.post("/platform/tenants", visit);
        }
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label="Name"
                    required
                    data-autofocus
                    value={form.data.name}
                    onChange={(event) => {
                        const name = event.currentTarget.value;
                        form.setData((data) => ({
                            ...data,
                            name,
                            slug: slugTouched ? data.slug : slugify(name),
                        }));
                    }}
                    error={form.errors.name}
                />
                <TextInput
                    label="Slug"
                    description="Letters, numbers and dashes."
                    required
                    value={form.data.slug}
                    onChange={(event) => {
                        setSlugTouched(true);
                        form.setData("slug", event.currentTarget.value);
                    }}
                    error={form.errors.slug}
                />
                <TextInput
                    label="Domain"
                    description={
                        tenant
                            ? "Members sign in here. Changing it means they'll have to sign in again on the new domain."
                            : "Members sign in here, such as acme.example.com."
                    }
                    required
                    value={form.data.domain}
                    onChange={(event) => form.setData("domain", event.currentTarget.value)}
                    error={form.errors.domain}
                />
                {!tenant && (
                    <>
                        <Divider label="First admin (optional)" labelPosition="left" mt="xs" />
                        <Text size="xs" c="dimmed" mt={-8}>
                            They get the organization's protected Admin role. A new account gets an
                            email to choose its password; an existing one just joins. Leave these
                            empty to add an admin later.
                        </Text>
                        <TextInput
                            label="Name"
                            description="Needed only for someone without an account."
                            value={form.data.admin_name}
                            onChange={(event) =>
                                form.setData("admin_name", event.currentTarget.value)
                            }
                            error={form.errors.admin_name}
                        />
                        <TextInput
                            label="Email"
                            type="email"
                            value={form.data.admin_email}
                            onChange={(event) =>
                                form.setData("admin_email", event.currentTarget.value)
                            }
                            error={form.errors.admin_email}
                        />
                        <Divider mt="xs" />
                    </>
                )}
                {!tenant && (
                    <Checkbox.Group
                        label="Allowed permissions"
                        description="What its roles and grants may use. You can change this later."
                        value={form.data.permissions}
                        onChange={(value) =>
                            form.setData("permissions", value as Tenant["permissions"])
                        }
                        error={form.errors.permissions}
                    >
                        <Stack gap="xs" mt="xs">
                            {options.map((permission) => (
                                <Checkbox
                                    key={permission.name}
                                    value={permission.name}
                                    label={permission.label}
                                />
                            ))}
                        </Stack>
                    </Checkbox.Group>
                )}
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {tenant ? "Save organization" : "Create organization"}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function deleteTenant(tenant: Tenant) {
    modals.openConfirmModal({
        title: `Delete ${tenant.name}?`,
        children:
            "Its roles, grants and allowed permissions are deleted too. This can't be undone.",
        labels: { confirm: "Delete organization", cancel: "Cancel" },
        confirmProps: { color: "red" },
        onConfirm: () => router.delete(`/platform/tenants/${tenant.id}`, { preserveScroll: true }),
    });
}

function PermissionsForm({
    tenant,
    options,
    onDone,
}: {
    tenant: Tenant;
    options: PermissionOption[];
    onDone: () => void;
}) {
    const form = useForm({ permissions: tenant.permissions });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.patch(`/platform/tenants/${tenant.id}/permissions`, {
            preserveScroll: true,
            onSuccess: onDone,
        });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Checkbox.Group
                    label="Allowed permissions"
                    description="The organization's roles and grants can only use these. Taking one away stops it working there, without changing anyone's roles."
                    value={form.data.permissions}
                    onChange={(value) =>
                        form.setData("permissions", value as Tenant["permissions"])
                    }
                    error={form.errors.permissions}
                >
                    <Stack gap="xs" mt="xs">
                        {options.map((permission) => (
                            <Checkbox
                                key={permission.name}
                                value={permission.name}
                                label={<PermissionLabel permission={permission} />}
                                description={permission.description}
                            />
                        ))}
                    </Stack>
                </Checkbox.Group>
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        Save permissions
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function CopyForm({
    tenant,
    tenants,
    onDone,
}: {
    tenant: Tenant;
    tenants: TenantOption[];
    onDone: () => void;
}) {
    const form = useForm({ from_tenant_id: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(`/platform/tenants/${tenant.id}/permission-copies`, {
            preserveScroll: true,
            onSuccess: onDone,
        });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Select
                    label="Copy from"
                    description={`${tenant.name} will be allowed exactly what this organization is allowed.`}
                    placeholder="Choose an organization"
                    required
                    searchable
                    data-autofocus
                    data={tenants
                        .filter((other) => other.id !== tenant.id)
                        .map((other) => ({ value: other.id, label: other.name }))}
                    value={form.data.from_tenant_id || null}
                    onChange={(value) => form.setData("from_tenant_id", value ?? "")}
                    error={form.errors.from_tenant_id}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button
                        type="submit"
                        loading={form.processing}
                        disabled={!form.data.from_tenant_id}
                    >
                        Copy permissions
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function setProtected(role: TenantRole, protect: boolean) {
    const path = `/platform/roles/${role.id}/protection`;

    if (protect) {
        router.post(path, {}, { preserveScroll: true, preserveState: true });
        return;
    }

    modals.openConfirmModal({
        title: `Remove protection from ${role.name}?`,
        children:
            "The organization's role managers will be able to change, deactivate or delete it, and nobody will have to keep holding it. If it's their only protected role, they could lock themselves out.",
        labels: { confirm: "Remove protection", cancel: "Cancel" },
        confirmProps: { color: "red" },
        onConfirm: () => router.delete(path, { preserveScroll: true, preserveState: true }),
    });
}

/** The platform's rules for this organization's settings, over its rules for every organization. */
function SettingsList({ tenant }: { tenant: Tenant }) {
    return (
        <Stack gap="md">
            <Text size="sm" c="dimmed">
                A value set here applies to {tenant.name} only, in place of the{" "}
                <Anchor component={Link} href="/platform/settings" size="sm">
                    rule for every organization
                </Anchor>
                . Lock it to stop {tenant.name} changing it.
            </Text>
            {tenant.configs.map((config, index) => (
                <Stack key={`${tenant.id}-${config.key}`} gap="md">
                    {index > 0 && <Divider />}
                    <ConfigRuleRow
                        config={config}
                        basePath={`/platform/tenants/${tenant.id}/config-rules`}
                        scope={tenant.name}
                        inheritedFrom="the rule for every organization"
                    />
                </Stack>
            ))}
        </Stack>
    );
}

/** The features switched for this organization alone, each with its switch. */
function FeaturesList({ tenant }: { tenant: Tenant }) {
    return (
        <Stack gap="md">
            <Text size="sm" c="dimmed">
                These apply to {tenant.name} only. Every switch is recorded, and the{" "}
                <Anchor component={Link} href="/platform/features" size="sm">
                    Features page
                </Anchor>{" "}
                shows them across every organization.
            </Text>
            {tenant.features.map((feature, index) => (
                <Stack key={feature.name} gap="md">
                    {index > 0 && <Divider />}
                    <Group justify="space-between" wrap="nowrap" align="flex-start">
                        <Stack gap={4} style={{ minWidth: 0 }}>
                            <Text fw={600} size="sm">
                                {feature.label}
                            </Text>
                            {feature.description && (
                                <Text size="sm" c="dimmed">
                                    {feature.description}
                                </Text>
                            )}
                            <Text size="xs" c="dimmed">
                                {feature.last_change
                                    ? `Switched ${formatDate(feature.last_change.at)} by ${feature.last_change.by_name ?? "the console"}`
                                    : "Never switched"}
                            </Text>
                        </Stack>
                        <Switch
                            checked={feature.active}
                            aria-label={`${feature.label} for ${tenant.name}`}
                            onChange={(event) =>
                                router.put(
                                    `/platform/tenants/${tenant.id}/features/${encodeURIComponent(feature.name)}`,
                                    { active: event.currentTarget.checked },
                                    { preserveScroll: true, preserveState: true },
                                )
                            }
                        />
                    </Group>
                </Stack>
            ))}
        </Stack>
    );
}

/** The organization's roles, each with a switch for its protection. */
function RolesList({ tenant }: { tenant: Tenant }) {
    if (tenant.roles.length === 0) {
        return (
            <Text size="sm" c="dimmed">
                {tenant.name} has no roles yet.
            </Text>
        );
    }

    const protectedCount = tenant.roles.filter((role) => role.protected).length;

    return (
        <Stack gap="md">
            <Text size="sm" c="dimmed">
                Protected roles can't be changed, deactivated or deleted by the organization, and
                someone in it always holds them, so nobody gets locked out.
            </Text>
            {protectedCount === 0 && (
                <Text size="sm" c="orange">
                    No role is protected, so the organization could lose all of its admins.
                </Text>
            )}
            <Stack gap={0}>
                {tenant.roles.map((role, index) => (
                    <Stack key={role.id} gap={0}>
                        {index > 0 && <Divider my="sm" />}
                        <Group justify="space-between" wrap="nowrap" align="flex-start">
                            <Stack gap={2} style={{ minWidth: 0 }}>
                                <Group gap={6}>
                                    <Text size="sm" fw={500}>
                                        {role.name}
                                    </Text>
                                    {!role.active && (
                                        <Badge size="xs" variant="light" color="gray">
                                            Deactivated
                                        </Badge>
                                    )}
                                </Group>
                                {role.description && (
                                    <Text size="xs" c="dimmed" lineClamp={2}>
                                        {role.description}
                                    </Text>
                                )}
                                <Text size="xs" c="dimmed">
                                    {role.holder_count === 1
                                        ? "1 holder"
                                        : `${role.holder_count} holders`}
                                </Text>
                            </Stack>
                            <Switch
                                checked={role.protected}
                                disabled={!role.active && !role.protected}
                                label="Protected"
                                labelPosition="left"
                                onChange={(event) =>
                                    setProtected(role, event.currentTarget.checked)
                                }
                                aria-label={`Protect ${role.name}`}
                            />
                        </Group>
                    </Stack>
                ))}
            </Stack>
        </Stack>
    );
}

export default function PlatformTenantsIndex(props: PageProps) {
    const [dialog, setDialog] = useState<Dialog>(null);
    const close = () => setDialog(null);
    // Looked up on every render so the drawer shows each change once the page reloads.
    const rolesTenant =
        dialog?.kind === "roles"
            ? props.tenants.find((tenant) => tenant.id === dialog.tenantId)
            : undefined;
    const featuresTenant =
        dialog?.kind === "features"
            ? props.tenants.find((tenant) => tenant.id === dialog.tenantId)
            : undefined;
    const settingsTenant =
        dialog?.kind === "settings"
            ? props.tenants.find((tenant) => tenant.id === dialog.tenantId)
            : undefined;
    const [search, setSearch] = useState(props.filters.search);
    const searchLater = useDebouncedCallback((term: string) => {
        router.get("/platform/tenants", term.trim() ? { search: term.trim() } : {}, {
            preserveState: true,
            preserveScroll: true,
            replace: true,
        });
    }, 300);
    const options = new Map(
        props.permission_options.map((permission) => [permission.name, permission]),
    );

    const sections: ActionSection<Tenant>[] = [
        {
            actions: [
                {
                    key: "details",
                    label: "Edit details",
                    icon: <IconPencil size={16} />,
                    run: (tenant) => setDialog({ kind: "details", tenant }),
                },
                {
                    key: "logo",
                    label: "Change logo",
                    icon: <IconPhoto size={16} />,
                    run: (tenant) => setDialog({ kind: "logo", tenant }),
                },
                {
                    key: "permissions",
                    label: "Edit permissions",
                    icon: <IconKey size={16} />,
                    run: (tenant) => setDialog({ kind: "permissions", tenant }),
                },
                {
                    key: "roles",
                    label: "Roles",
                    icon: <IconShieldLock size={16} />,
                    run: (tenant) => setDialog({ kind: "roles", tenantId: tenant.id }),
                },
                {
                    key: "features",
                    label: "Features",
                    icon: <IconFlag size={16} />,
                    hidden: (tenant) => tenant.features.length === 0,
                    run: (tenant) => setDialog({ kind: "features", tenantId: tenant.id }),
                },
                {
                    key: "settings",
                    label: "Settings",
                    icon: <IconAdjustments size={16} />,
                    run: (tenant) => setDialog({ kind: "settings", tenantId: tenant.id }),
                },
                {
                    key: "copy",
                    label: "Copy from another organization",
                    icon: <IconCopy size={16} />,
                    hidden: () => props.tenant_options.length < 2,
                    run: (tenant) => setDialog({ kind: "copy", tenant }),
                },
            ],
        },
        {
            actions: [
                {
                    key: "delete",
                    label: "Delete",
                    icon: <IconTrash size={16} />,
                    color: "red",
                    disabled: (tenant) =>
                        tenant.member_count > 0
                            ? "Remove its members first"
                            : tenant.has_documents
                              ? "It has documents or signatures"
                              : false,
                    run: deleteTenant,
                },
            ],
        },
    ];

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Every organization on the platform, and the permissions its admins can build roles from and grant."
                actions={
                    <Button
                        size="sm"
                        leftSection={<IconPlus size={16} />}
                        onClick={() => setDialog({ kind: "new" })}
                    >
                        New organization
                    </Button>
                }
            />

            <Group justify="flex-end">
                <TextInput
                    placeholder="Search by name, slug or domain"
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => {
                        setSearch(event.currentTarget.value);
                        searchLater(event.currentTarget.value);
                    }}
                    w={{ base: "100%", sm: 280 }}
                    aria-label="Search organizations"
                />
            </Group>

            <Paper withBorder radius="sm">
                <ScrollArea>
                    <Table verticalSpacing="sm" horizontalSpacing="md" miw={640}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>Organization</Table.Th>
                                <Table.Th>Allowed permissions</Table.Th>
                                <Table.Th>Members</Table.Th>
                                <Table.Th />
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {props.tenants.map((tenant) => (
                                <Table.Tr key={tenant.id}>
                                    <Table.Td>
                                        <Group gap="sm" wrap="nowrap">
                                            {tenant.logo_url && (
                                                <Image
                                                    src={tenant.logo_url}
                                                    alt=""
                                                    h={28}
                                                    w="auto"
                                                    fit="contain"
                                                />
                                            )}
                                            <div>
                                                <Text size="sm" fw={500}>
                                                    {tenant.name}
                                                </Text>
                                                <Text size="xs" c="dimmed">
                                                    {tenant.domain}
                                                </Text>
                                            </div>
                                        </Group>
                                    </Table.Td>
                                    <Table.Td>
                                        <Group gap={4}>
                                            {tenant.permissions.length === 0 ? (
                                                <Text size="sm" c="dimmed">
                                                    None
                                                </Text>
                                            ) : (
                                                tenant.permissions.map((name) => {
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
                                        <Text size="sm">{tenant.member_count}</Text>
                                    </Table.Td>
                                    <Table.Td>
                                        <Group justify="flex-end">
                                            <ActionMenu item={tenant} sections={sections} />
                                        </Group>
                                    </Table.Td>
                                </Table.Tr>
                            ))}
                        </Table.Tbody>
                    </Table>
                </ScrollArea>
                {props.tenants.length === 0 && (
                    <Stack align="center" py="xl" gap="xs">
                        <IconBuilding size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed">
                            {props.filters.search
                                ? "No organizations match your search."
                                : "No organizations yet."}
                        </Text>
                    </Stack>
                )}
            </Paper>

            <Modal
                opened={dialog?.kind === "permissions"}
                onClose={close}
                title={`${dialog?.kind === "permissions" ? dialog.tenant.name : "Organization"} permissions`}
                size="lg"
            >
                {dialog?.kind === "permissions" && (
                    <PermissionsForm
                        key={dialog.tenant.id}
                        tenant={dialog.tenant}
                        options={props.permission_options}
                        onDone={close}
                    />
                )}
            </Modal>

            <Modal
                opened={dialog?.kind === "new" || dialog?.kind === "details"}
                onClose={close}
                title={
                    dialog?.kind === "details" ? `Edit ${dialog.tenant.name}` : "New organization"
                }
                size="lg"
            >
                {(dialog?.kind === "new" || dialog?.kind === "details") && (
                    <TenantForm
                        key={dialog.kind === "details" ? dialog.tenant.id : "new"}
                        tenant={dialog.kind === "details" ? dialog.tenant : null}
                        options={props.permission_options}
                        onDone={close}
                    />
                )}
            </Modal>

            <Modal
                opened={dialog?.kind === "logo"}
                onClose={close}
                title={`${dialog?.kind === "logo" ? dialog.tenant.name : "Organization"} logo`}
            >
                {dialog?.kind === "logo" && (
                    <LogoForm
                        key={dialog.tenant.id}
                        logoUrl={dialog.tenant.logo_url}
                        tenantId={dialog.tenant.id}
                        organizationName={dialog.tenant.name}
                        onDone={close}
                    />
                )}
            </Modal>

            <Drawer
                opened={dialog?.kind === "roles"}
                onClose={close}
                position="right"
                size="md"
                title={`${rolesTenant?.name ?? "Organization"} roles`}
            >
                {rolesTenant && <RolesList tenant={rolesTenant} />}
            </Drawer>

            <Drawer
                opened={dialog?.kind === "features"}
                onClose={close}
                position="right"
                size="md"
                title={`${featuresTenant?.name ?? "Organization"} features`}
            >
                {featuresTenant && <FeaturesList tenant={featuresTenant} />}
            </Drawer>

            <Drawer
                opened={dialog?.kind === "settings"}
                onClose={close}
                position="right"
                size="md"
                title={`${settingsTenant?.name ?? "Organization"} settings`}
            >
                {settingsTenant && <SettingsList tenant={settingsTenant} />}
            </Drawer>

            <Modal
                opened={dialog?.kind === "copy"}
                onClose={close}
                title={`Copy permissions to ${dialog?.kind === "copy" ? dialog.tenant.name : "organization"}`}
            >
                {dialog?.kind === "copy" && (
                    <CopyForm
                        key={dialog.tenant.id}
                        tenant={dialog.tenant}
                        tenants={props.tenant_options}
                        onDone={close}
                    />
                )}
            </Modal>
        </Stack>
    );
}
