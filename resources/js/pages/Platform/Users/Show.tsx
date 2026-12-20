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
import { useTranslation } from "react-i18next";
import AccessManager from "@/components/AccessManager";
import Invitations, { showInvitationLink } from "@/components/Invitations";
import PageHeader from "@/components/PageHeader";
import { createPasswordLink, showPasswordLink } from "@/components/PasswordLink";
import i18n from "@/i18n";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformUserPageProps"];
type User = PageProps["user"];
type Membership = PageProps["memberships"][number];

function DetailsForm({ user, memberships }: { user: User; memberships: Membership[] }) {
    const { t } = useTranslation("platform");

    const waiting = memberships.filter((membership) => membership.pending_signatures > 0);

    const form = useForm({
        name: user.name,
        email: user.email,
        platform_admin: user.platform_admin,
        disabled: Boolean(user.disabled_at),
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.patch(url.PATCH("/platform/users/{user}", { params: { path: { user: user.id } } }), {
            preserveScroll: true,
        });
    }

    return (
        <Paper withBorder radius="sm" p="md">
            <Title order={4} mb="sm">
                {t("show.details")}
            </Title>
            <form onSubmit={submit}>
                <Stack gap="md">
                    <Group grow align="flex-start">
                        <TextInput
                            label={t("show.name")}
                            required
                            value={form.data.name}
                            onChange={(event) => form.setData("name", event.currentTarget.value)}
                            error={form.errors.name}
                        />
                        <TextInput
                            label={t("show.email")}
                            type="email"
                            required
                            value={form.data.email}
                            onChange={(event) => form.setData("email", event.currentTarget.value)}
                            error={form.errors.email}
                        />
                    </Group>
                    <Switch
                        label={t("show.platformAdmin")}
                        description={t("show.canManageEveryOrganization")}
                        checked={form.data.platform_admin}
                        disabled={user.is_you}
                        onChange={(event) =>
                            form.setData("platform_admin", event.currentTarget.checked)
                        }
                        error={form.errors.platform_admin}
                    />
                    <Switch
                        label={t("show.disabled")}
                        description={t("show.blocksSigningInAnd")}
                        color="red"
                        checked={form.data.disabled}
                        disabled={user.is_you}
                        onChange={(event) => form.setData("disabled", event.currentTarget.checked)}
                        error={form.errors.disabled}
                    />
                    {form.data.disabled && !user.disabled_at && waiting.length > 0 && (
                        <Alert color="orange" title={t("show.stillHasToSign", { name: user.name })}>
                            <Stack gap={4}>
                                {waiting.map((membership) => (
                                    <Text key={membership.id} size="sm">
                                        {t("show.in", {
                                            count: membership.pending_signatures,
                                            name: membership.tenant.name,
                                        })}
                                    </Text>
                                ))}
                                <Text size="sm">{t("show.onceDisabledTheseWait")}</Text>
                            </Stack>
                        </Alert>
                    )}
                    <Group justify="flex-end">
                        <Button type="submit" loading={form.processing} disabled={!form.isDirty}>
                            {t("show.saveDetails")}
                        </Button>
                    </Group>
                </Stack>
            </form>
        </Paper>
    );
}

function sendPasswordReset(user: User) {
    modals.openConfirmModal({
        title: i18n.t("platform:show.sendAPasswordReset", { name: user.name }),
        children: i18n.t("platform:show.weLlEmailA", { email: user.email }),
        labels: {
            confirm: i18n.t("platform:show.sendLink"),
            cancel: i18n.t("platform:show.cancel"),
        },
        onConfirm: () =>
            router.post(
                url.POST("/platform/users/{user}/password-reset", {
                    params: { path: { user: user.id } },
                }),
                {},
                { preserveScroll: true, onSuccess: (page) => showPasswordLink(page.flash, user) },
            ),
    });
}

function resetTwoFactor(user: User) {
    modals.openConfirmModal({
        title: i18n.t("platform:show.resetSTwoFactor", { name: user.name }),
        children: i18n.t("platform:show.onlyDoThisOnce"),
        labels: { confirm: i18n.t("platform:show.reset"), cancel: i18n.t("platform:show.cancel") },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(
                url.DELETE("/platform/users/{user}/two-factor", {
                    params: { path: { user: user.id } },
                }),
                { preserveScroll: true },
            ),
    });
}

function impersonate(user: User, membership: Membership) {
    modals.openConfirmModal({
        title: i18n.t("platform:show.impersonateIn", {
            name: user.name,
            organization: membership.tenant.name,
        }),
        children: i18n.t("platform:show.youLlBeTaken", {
            domain: membership.tenant.domain,
            name: user.name,
        }),
        labels: {
            confirm: i18n.t("platform:show.impersonate"),
            cancel: i18n.t("platform:show.cancel"),
        },
        confirmProps: { color: "orange" },
        onConfirm: () =>
            router.post(
                url.POST("/platform/users/{user}/impersonation", {
                    params: { path: { user: user.id } },
                }),
                {
                    tenant_id: membership.tenant.id,
                },
            ),
    });
}

function removeMembership(user: User, membership: Membership) {
    modals.openConfirmModal({
        title: i18n.t("platform:show.removeFrom", {
            name: user.name,
            organization: membership.tenant.name,
        }),
        children: (
            <Stack gap="sm">
                <Text size="sm">{i18n.t("platform:show.theyWonTBe")}</Text>
                {membership.pending_signatures > 0 && (
                    <Alert color="orange">
                        {i18n.t("platform:show.theyStillHaveTo", {
                            count: membership.pending_signatures,
                        })}
                    </Alert>
                )}
            </Stack>
        ),
        labels: { confirm: i18n.t("platform:show.remove"), cancel: i18n.t("platform:show.cancel") },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(
                url.DELETE("/platform/memberships/{tenant_user}", {
                    params: { path: { tenant_user: membership.id } },
                }),
                { preserveScroll: true },
            ),
    });
}

function MembershipCard({ props, membership }: { props: PageProps; membership: Membership }) {
    const { t } = useTranslation("platform");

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
                        {t("show.memberSince", {
                            domain: membership.tenant.domain,
                            joinedAt: formatDate(membership.joined_at),
                        })}
                    </Text>
                </div>
                <Group gap="xs" wrap="nowrap">
                    <Button
                        size="xs"
                        variant="light"
                        leftSection={<IconBell size={14} />}
                        onClick={() =>
                            router.get(url.GET("/platform/notifications"), {
                                tenant_id: membership.tenant.id,
                                user_id: user.id,
                            })
                        }
                    >
                        {t("show.notifications")}
                    </Button>
                    {!user.is_you && !user.disabled_at && (
                        <Button
                            size="xs"
                            variant="light"
                            color="orange"
                            leftSection={<IconUserShare size={14} />}
                            onClick={() => impersonate(user, membership)}
                        >
                            {t("show.impersonate")}
                        </Button>
                    )}
                    <Button
                        size="xs"
                        variant="subtle"
                        color="red"
                        leftSection={<IconUserMinus size={14} />}
                        onClick={() => removeMembership(user, membership)}
                    >
                        {t("show.remove")}
                    </Button>
                </Group>
            </Group>

            <AccessManager
                userName={user.name}
                access={membership.access}
                canDelete
                routes={{
                    assignRole: url.POST("/platform/users/{user}/role-assignments", {
                        params: { path: { user: user.id } },
                    }),
                    grantPermission: url.POST("/platform/users/{user}/permission-assignments", {
                        params: { path: { user: user.id } },
                    }),
                    roleAssignment: (id) =>
                        url.PATCH("/platform/role-assignments/{role_assignment}", {
                            params: { path: { role_assignment: id } },
                        }),
                    permissionAssignment: (id) =>
                        url.PATCH("/platform/permission-assignments/{permission_assignment}", {
                            params: { path: { permission_assignment: id } },
                        }),
                    extra: { tenant_id: membership.tenant.id },
                }}
            />
        </Paper>
    );
}

function AddMembership({ props }: { props: PageProps }) {
    const { t } = useTranslation("platform");

    const [tenantId, setTenantId] = useState<string | null>(null);
    const form = useForm({ email: props.user.email });

    if (props.tenant_options.length === 0) return null;

    function submit(event: FormEvent) {
        event.preventDefault();
        if (!tenantId) return;

        form.transform(() => ({ email: props.user.email }));
        form.post(
            url.POST("/platform/tenants/{tenant}/invitations", {
                params: { path: { tenant: tenantId } },
            }),
            {
                preserveScroll: true,
                onSuccess: (page) => {
                    setTenantId(null);
                    showInvitationLink(page.flash, props.user.email, t("show.theInvitationIsOn"));
                },
            },
        );
    }

    return (
        <Paper withBorder radius="sm" p="md">
            <form onSubmit={submit}>
                <Group align="flex-end">
                    <Select
                        label={t("show.addToAnOrganization")}
                        description={t("show.theyJoinOnceThey")}
                        placeholder={t("show.chooseAnOrganization")}
                        searchable
                        data={props.tenant_options.map((tenant) => ({
                            value: tenant.id,
                            label: `${tenant.name} (${tenant.domain})`,
                        }))}
                        value={tenantId}
                        onChange={setTenantId}
                        error={form.errors.email}
                        style={{ flex: 1 }}
                    />
                    <Button type="submit" disabled={!tenantId} loading={form.processing}>
                        {t("show.invite")}
                    </Button>
                </Group>
            </form>
        </Paper>
    );
}

export default function PlatformUserShow(props: PageProps) {
    const { t } = useTranslation("platform");

    const { user } = props;

    return (
        <Stack gap="lg">
            <Anchor component={Link} href={url.GET("/platform/users")} size="sm">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    {t("show.allUsers")}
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
                            href={url.GET("/platform/users/{user}/log", {
                                params: { path: { user: user.id } },
                            })}
                        >
                            {t("show.log")}
                        </Button>
                        <Button
                            size="sm"
                            variant="default"
                            leftSection={<IconLink size={16} />}
                            onClick={() =>
                                createPasswordLink(
                                    url.POST("/platform/users/{user}/password-reset-link", {
                                        params: { path: { user: user.id } },
                                    }),
                                    user,
                                )
                            }
                        >
                            {t("show.createResetLink")}
                        </Button>
                        <Button
                            size="sm"
                            variant="default"
                            leftSection={<IconKey size={16} />}
                            onClick={() => sendPasswordReset(user)}
                        >
                            {t("show.sendPasswordReset")}
                        </Button>
                        {user.two_factor && !user.is_you && !user.platform_admin && (
                            <Button
                                size="sm"
                                variant="default"
                                color="red"
                                leftSection={<IconShieldOff size={16} />}
                                onClick={() => resetTwoFactor(user)}
                            >
                                {t("show.resetTwoFactor")}
                            </Button>
                        )}
                    </Group>
                }
            />

            <Group gap="xs">
                {user.platform_admin && (
                    <Badge variant="light" leftSection={<IconShieldStar size={12} />}>
                        {t("show.platformAdmin")}
                    </Badge>
                )}
                {user.disabled_at && (
                    <Badge variant="light" color="red" leftSection={<IconBan size={12} />}>
                        {t("show.disabledSince", { disabledAt: formatDate(user.disabled_at) })}
                    </Badge>
                )}
            </Group>

            <DetailsForm
                key={`${user.id}-${user.email}-${user.disabled_at}`}
                user={user}
                memberships={props.memberships}
            />

            <Title order={3}>{t("show.organizations")}</Title>

            {props.memberships.length === 0 && (
                <Text size="sm" c="dimmed">
                    {t("show.theyDonTBelong")}
                </Text>
            )}

            {props.memberships.map((membership) => (
                <MembershipCard key={membership.id} props={props} membership={membership} />
            ))}

            <Invitations invitations={props.invitations} platform />

            <AddMembership props={props} />
        </Stack>
    );
}
