import { Link, router, useForm } from "@inertiajs/react";
import {
    Anchor,
    Badge,
    Button,
    Checkbox,
    Divider,
    Drawer,
    EmptyState,
    Group,
    Image,
    Modal,
    Paper,
    ScrollArea,
    SegmentedControl,
    Select,
    Stack,
    Switch,
    Table,
    Text,
    Textarea,
    TextInput,
} from "@mantine/core";
import {
    IconAdjustments,
    IconBuilding,
    IconCopy,
    IconFlag,
    IconKey,
    IconPencil,
    IconPhoto,
    IconPlayerTrackNext,
    IconPlus,
    IconReceipt,
    IconRepeat,
    IconSearch,
    IconShieldLock,
    IconTrash,
    IconUserPlus,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection, rowProps } from "@/components/ActionMenu";
import { configRoutes } from "@/components/ConfigRow";
import ConfigRuleRow from "@/components/ConfigRuleRow";
import { EnglishText } from "@/components/EnglishText";
import Invitations, { showInvitationLink } from "@/components/Invitations";
import LogoForm from "@/components/LogoForm";
import PageHeader from "@/components/PageHeader";
import { PermissionBadges, PermissionChecklist } from "@/components/PermissionLabel";
import { useSearchField } from "@/hooks/use-search-field";
import i18n from "@/i18n";
import { confirm } from "@/lib/confirm";
import { describeChange } from "@/lib/features";
import { formatDate } from "@/lib/format";
import { url, visitFiltered } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformTenantsPageProps"];
type Tenant = PageProps["tenants"][number];
type PermissionOption = PageProps["permission_options"][number];
type TenantOption = PageProps["tenant_options"][number];

type TenantRole = Tenant["roles"][number];

type Dialog =
    | {
          kind: "permissions" | "copy" | "details" | "logo" | "plan" | "renewal" | "end-term";
          tenant: Tenant;
      }
    | { kind: "roles" | "features" | "settings" | "invitations"; tenantId: string }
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
    regions,
    onDone,
}: {
    tenant: Tenant | null;
    options: PermissionOption[];
    /** The regions with tax rates. */
    regions: string[];
    onDone: () => void;
}) {
    const { t } = useTranslation("platform");

    const form = useForm({
        name: tenant?.name ?? "",
        slug: tenant?.slug ?? "",
        domain: tenant?.domain ?? "",
        region: tenant?.region ?? "MV",
        tax_category: tenant?.tax_category ?? "general",
        permissions: options.map((option) => option.name),
        admin_email: "",
    });
    const [slugTouched, setSlugTouched] = useState(tenant !== null);

    function submit(event: FormEvent) {
        event.preventDefault();
        const visit = { preserveScroll: true, onSuccess: onDone };

        if (tenant) {
            form.transform(({ permissions: _, admin_email: _email, ...details }) => details);

            form.patch(
                url.PATCH("/platform/tenants/{tenant}", {
                    params: { path: { tenant: tenant.id } },
                }),
                visit,
            );
        } else {
            // The first admin is optional, so an empty field is left out.
            form.transform(({ admin_email, region: _, tax_category: _category, ...details }) => ({
                ...details,
                admin_email: admin_email.trim() || null,
            }));
            form.post(url.POST("/platform/tenants"), {
                preserveScroll: true,
                onSuccess: (page) => {
                    onDone();
                    const email = form.data.admin_email.trim();
                    showInvitationLink(page.flash, email, t("index.theInvitationIsOn"));
                },
            });
        }
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label={t("index.name")}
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
                    label={t("index.slug")}
                    description={t("index.lettersNumbersAndDashes")}
                    required
                    value={form.data.slug}
                    onChange={(event) => {
                        setSlugTouched(true);
                        form.setData("slug", event.currentTarget.value);
                    }}
                    error={form.errors.slug}
                />
                <TextInput
                    label={t("index.domain")}
                    description={
                        tenant ? t("index.membersSignInHere") : t("index.membersSignInHere2")
                    }
                    required
                    value={form.data.domain}
                    onChange={(event) => form.setData("domain", event.currentTarget.value)}
                    error={form.errors.domain}
                />
                {tenant && (
                    <Group grow align="flex-start">
                        <Select
                            label={t("index.taxRegion")}
                            description={t("index.taxRegionHint")}
                            allowDeselect={false}
                            data={
                                regions.includes(form.data.region)
                                    ? regions
                                    : [...regions, form.data.region]
                            }
                            value={form.data.region}
                            onChange={(value) => value && form.setData("region", value)}
                            error={form.errors.region}
                        />
                        <Select
                            label={t("index.taxCategory")}
                            description={t("index.taxCategoryHint")}
                            allowDeselect={false}
                            data={[
                                { value: "general", label: t("index.taxGeneral") },
                                { value: "tourism", label: t("index.taxTourism") },
                            ]}
                            value={form.data.tax_category}
                            onChange={(value) =>
                                value &&
                                form.setData("tax_category", value as Tenant["tax_category"])
                            }
                            error={form.errors.tax_category}
                        />
                    </Group>
                )}
                {!tenant && (
                    <>
                        <Divider
                            label={t("index.firstAdminOptional")}
                            labelPosition="left"
                            mt="xs"
                        />
                        <Text size="xs" c="dimmed" mt={-8}>
                            {t("index.theyGetTheOrganization")}
                        </Text>
                        <TextInput
                            label={t("index.email")}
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
                        label={t("index.allowedPermissions")}
                        description={t("index.whatItsRolesAnd")}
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
                                    label={<EnglishText>{permission.label}</EnglishText>}
                                />
                            ))}
                        </Stack>
                    </Checkbox.Group>
                )}
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("index.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {tenant ? t("index.saveOrganization") : t("index.createOrganization")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function InviteForm({ tenant }: { tenant: Tenant }) {
    const { t } = useTranslation("platform");

    const form = useForm({ email: "", as_admin: tenant.member_count === 0 });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(
            url.POST("/platform/tenants/{tenant}/invitations", {
                params: { path: { tenant: tenant.id } },
            }),
            {
                preserveScroll: true,
                onSuccess: (page) => {
                    const email = form.data.email.trim();
                    form.setData("email", "");
                    showInvitationLink(page.flash, email, t("index.theInvitationIsOn"));
                },
            },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label={t("index.email")}
                    description={t("index.theyJoinOnceThey")}
                    type="email"
                    required
                    data-autofocus
                    value={form.data.email}
                    onChange={(event) => form.setData("email", event.currentTarget.value)}
                    error={form.errors.email}
                />
                <Checkbox
                    label={t("index.inviteAsAdmin")}
                    description={t("index.adminsHoldTheProtected")}
                    checked={form.data.as_admin}
                    onChange={(event) => form.setData("as_admin", event.currentTarget.checked)}
                />
                <Group justify="flex-end">
                    <Button type="submit" loading={form.processing}>
                        {t("index.invite")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function deleteTenant(tenant: Tenant) {
    confirm({
        title: i18n.t("platform:index.delete", { name: tenant.name }),
        children: i18n.t("platform:index.itsRolesGrantsAnd"),
        labels: {
            confirm: i18n.t("platform:index.deleteOrganization"),
            cancel: i18n.t("platform:index.cancel"),
        },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(
                url.DELETE("/platform/tenants/{tenant}", {
                    params: { path: { tenant: tenant.id } },
                }),
                { preserveScroll: true },
            ),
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
    const { t } = useTranslation("platform");

    const form = useForm({ permissions: tenant.permissions });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.patch(
            url.PATCH("/platform/tenants/{tenant}/permissions", {
                params: { path: { tenant: tenant.id } },
            }),
            {
                preserveScroll: true,
                onSuccess: onDone,
            },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <PermissionChecklist
                    label={t("index.allowedPermissions")}
                    description={t("index.theOrganizationSRoles")}
                    permissions={options}
                    value={form.data.permissions}
                    onChange={(value) => form.setData("permissions", value)}
                    error={form.errors.permissions}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("index.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {t("index.savePermissions")}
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
    const { t } = useTranslation("platform");

    const form = useForm({ from_tenant_id: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(
            url.POST("/platform/tenants/{tenant}/permission-copies", {
                params: { path: { tenant: tenant.id } },
            }),
            {
                preserveScroll: true,
                onSuccess: onDone,
            },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Select
                    label={t("index.copyFrom")}
                    description={t("index.willBeAllowedExactly", { name: tenant.name })}
                    placeholder={t("index.chooseAnOrganization")}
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
                        {t("index.cancel")}
                    </Button>
                    <Button
                        type="submit"
                        loading={form.processing}
                        disabled={!form.data.from_tenant_id}
                    >
                        {t("index.copyPermissions")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function setProtected(role: TenantRole, protect: boolean) {
    const target = { params: { path: { role: role.id } } };

    if (protect) {
        router.post(
            url.POST("/platform/roles/{role}/protection", target),
            {},
            { preserveScroll: true, preserveState: true },
        );
        return;
    }

    confirm({
        title: i18n.t("platform:index.removeProtectionFrom", { name: role.name }),
        children: i18n.t("platform:index.theOrganizationSRole"),
        labels: {
            confirm: i18n.t("platform:index.removeProtection"),
            cancel: i18n.t("platform:index.cancel"),
        },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(url.DELETE("/platform/roles/{role}/protection", target), {
                preserveScroll: true,
                preserveState: true,
            }),
    });
}

/** The platform's rules for this organization's settings, over its rules for every organization. */
function SettingsList({ tenant }: { tenant: Tenant }) {
    const { t } = useTranslation("platform");

    return (
        <Stack gap="md">
            <Text size="sm" c="dimmed">
                <Trans
                    t={t}
                    i18nKey="index.settingsApplyTo"
                    values={{ name: tenant.name }}
                    components={{
                        link: (
                            <Anchor
                                component={Link}
                                href={url.GET("/platform/settings")}
                                size="sm"
                            />
                        ),
                    }}
                />
            </Text>
            {tenant.configs.map((config, index) => (
                <Stack key={`${tenant.id}-${config.key}`} gap="md">
                    {index > 0 && <Divider />}
                    <ConfigRuleRow
                        config={config}
                        routes={configRoutes.tenantRules(tenant.id)}
                        scope={tenant.name}
                        inheritedFrom={t("index.theRuleForEveryOrganization")}
                    />
                </Stack>
            ))}
        </Stack>
    );
}

/** The features switched for this organization alone, each with its switch. */
function FeaturesList({ tenant }: { tenant: Tenant }) {
    const { t } = useTranslation("platform");

    return (
        <Stack gap="md">
            <Text size="sm" c="dimmed">
                <Trans
                    t={t}
                    i18nKey="index.featuresApplyTo"
                    values={{ name: tenant.name }}
                    components={{
                        link: (
                            <Anchor
                                component={Link}
                                href={url.GET("/platform/features")}
                                size="sm"
                            />
                        ),
                    }}
                />
            </Text>
            {tenant.features.map((feature, index) => (
                <Stack key={feature.name} gap="md">
                    {index > 0 && <Divider />}
                    <Group justify="space-between" wrap="nowrap" align="flex-start">
                        <Stack gap={4} style={{ minWidth: 0 }}>
                            <Text fw={600} size="sm">
                                <EnglishText>{feature.label}</EnglishText>
                            </Text>
                            {feature.description && (
                                <Text size="sm" c="dimmed">
                                    <EnglishText>{feature.description}</EnglishText>
                                </Text>
                            )}
                            <Text size="xs" c="dimmed">
                                {describeChange(feature.last_change)}
                            </Text>
                        </Stack>
                        <Switch
                            checked={feature.active}
                            aria-label={t("index.for", { label: feature.label, name: tenant.name })}
                            onChange={(event) =>
                                router.put(
                                    url.PUT("/platform/tenants/{tenant}/features/{feature}", {
                                        params: {
                                            path: { tenant: tenant.id, feature: feature.name },
                                        },
                                    }),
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
    const { t } = useTranslation("platform");

    if (tenant.roles.length === 0) {
        return (
            <Text size="sm" c="dimmed">
                {t("index.hasNoRolesYet", { name: tenant.name })}
            </Text>
        );
    }

    const protectedCount = tenant.roles.filter((role) => role.protected).length;

    return (
        <Stack gap="md">
            <Text size="sm" c="dimmed">
                {t("index.protectedRolesCanT")}
            </Text>
            {protectedCount === 0 && (
                <Text size="sm" c="orange">
                    {t("index.noRoleIsProtected")}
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
                                            {t("index.deactivated")}
                                        </Badge>
                                    )}
                                </Group>
                                {role.description && (
                                    <Text size="xs" c="dimmed" lineClamp={2}>
                                        {role.description}
                                    </Text>
                                )}
                                <Text size="xs" c="dimmed">
                                    {t("index.holders", { count: role.holder_count })}
                                </Text>
                            </Stack>
                            <Switch
                                checked={role.protected}
                                disabled={!role.active && !role.protected}
                                label={t("index.protected")}
                                labelPosition="left"
                                onChange={(event) =>
                                    setProtected(role, event.currentTarget.checked)
                                }
                                aria-label={t("index.protect", { name: role.name })}
                            />
                        </Group>
                    </Stack>
                ))}
            </Stack>
        </Stack>
    );
}

/** Moves an organization to a plan now, with the payment waived. */
/** Ends an organization's term now, or in a few days, to try renewals out. Shown locally only. */
function EndTermForm({ tenant, onDone }: { tenant: Tenant; onDone: () => void }) {
    const { t } = useTranslation("platform");
    const [sending, setSending] = useState(false);

    function end(inDays: number) {
        setSending(true);
        router.post(
            url.POST("/platform/tenants/{tenant}/term-end", {
                params: { path: { tenant: tenant.id } },
            }),
            { in_days: inDays },
            { preserveScroll: true, onSuccess: onDone, onFinish: () => setSending(false) },
        );
    }

    return (
        <Stack gap="md">
            <Text size="sm" c="dimmed">
                {t("index.endTermHint", { plan: tenant.plan.name })}
            </Text>
            <Group justify="flex-end">
                <Button variant="default" disabled={sending} onClick={() => end(3)}>
                    {t("index.endTermSoon")}
                </Button>
                <Button color="red" loading={sending} onClick={() => end(0)}>
                    {t("index.endTermNow")}
                </Button>
            </Group>
        </Stack>
    );
}

const renewalPayments = ["pay_ahead", "bill_monthly", "waived"] as const;
type RenewalPayment = (typeof renewalPayments)[number];

const renewalLabels = {
    pay_ahead: {
        labelKey: "index.renewPayAhead",
        hint: "index.renewPayAheadHint",
        badge: "index.renewsPayAhead",
    },
    bill_monthly: {
        labelKey: "index.renewBillMonthly",
        hint: "index.renewBillMonthlyHint",
        badge: "index.renewsBillMonthly",
    },
    waived: {
        labelKey: "index.renewWaived",
        hint: "index.renewWaivedHint",
        badge: "index.renewsWaived",
    },
} as const;

/** Whether an organization's term renews by itself when it ends, how that's paid, and at what price. */
function RenewalForm({ tenant, onDone }: { tenant: Tenant; onDone: () => void }) {
    const { t } = useTranslation("platform");
    const form = useForm({
        automatic: tenant.plan.renews_automatically,
        payment: tenant.plan.renewal_payment as RenewalPayment,
        price: tenant.plan.renewal_price ?? "",
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(
            url.PUT("/platform/tenants/{tenant}/renewal", {
                params: { path: { tenant: tenant.id } },
            }),
            { preserveScroll: true, onSuccess: onDone },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Text size="sm" c="dimmed">
                    {t("index.renewalHint", { plan: tenant.plan.name })}
                </Text>
                {tenant.plan.next_plan_name && (
                    <Text size="sm">
                        {t("index.renewalScheduledFirst", { plan: tenant.plan.next_plan_name })}
                    </Text>
                )}
                <Switch
                    label={t("index.renewAutomatically")}
                    checked={form.data.automatic}
                    onChange={(event) => form.setData("automatic", event.currentTarget.checked)}
                    error={form.errors.automatic}
                />
                {form.data.automatic && (
                    <>
                        <Stack gap={4}>
                            <Text size="sm" fw={500}>
                                {t("index.payment")}
                            </Text>
                            <SegmentedControl
                                fullWidth
                                value={form.data.payment}
                                onChange={(value) =>
                                    form.setData("payment", value as RenewalPayment)
                                }
                                data={renewalPayments.map((value) => ({
                                    value,
                                    label: t(renewalLabels[value].labelKey),
                                }))}
                            />
                            <Text size="xs" c="dimmed">
                                {t(renewalLabels[form.data.payment].hint)}
                            </Text>
                        </Stack>
                        {form.data.payment !== "waived" && (
                            <TextInput
                                label={t("index.renewalPrice")}
                                description={t("index.renewalPriceHint", {
                                    price: tenant.plan.price,
                                })}
                                inputMode="decimal"
                                value={form.data.price}
                                onChange={(event) =>
                                    form.setData("price", event.currentTarget.value)
                                }
                                error={form.errors.price}
                            />
                        )}
                    </>
                )}
                <Group justify="flex-end">
                    <Button type="submit" loading={form.processing}>
                        {t("index.save")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

const givenAs = ["waived", "paid", "active_unpaid", "awaiting_payment"] as const;
type GivenAs = (typeof givenAs)[number];

const givenAsLabels = {
    waived: { labelKey: "index.paymentWaived", hint: "index.paymentWaivedHint" },
    paid: { labelKey: "index.paymentPaid", hint: "index.paymentPaidHint" },
    active_unpaid: { labelKey: "index.paymentMonthly", hint: "index.paymentMonthlyHint" },
    awaiting_payment: { labelKey: "index.paymentAsk", hint: "index.paymentAskHint" },
} as const;

function TenantPlanForm({
    tenant,
    plans,
    onDone,
}: {
    tenant: Tenant;
    plans: PageProps["plan_options"];
    onDone: () => void;
}) {
    const { t } = useTranslation("platform");
    const form = useForm({
        plan_id: tenant.plan.id,
        status: "waived" as GivenAs,
        amount: "",
        reason: "",
        starts: "now" as "now" | "term_end",
    });
    const chosen = plans.find((plan) => plan.id === form.data.plan_id);
    const charged = form.data.status !== "waived";

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(
            url.PUT("/platform/tenants/{tenant}/plan", { params: { path: { tenant: tenant.id } } }),
            { preserveScroll: true, onSuccess: onDone },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Text size="sm" c="dimmed">
                    {t("index.changePlanHint")}
                </Text>
                {tenant.plan.ends_at && (
                    <Stack gap={4}>
                        <Text size="sm" fw={500}>
                            {t("index.starts")}
                        </Text>
                        <SegmentedControl
                            fullWidth
                            value={form.data.starts}
                            onChange={(value) =>
                                form.setData("starts", value as typeof form.data.starts)
                            }
                            data={[
                                { value: "now", label: t("index.startsNow") },
                                {
                                    value: "term_end",
                                    label: t("index.startsAtTermEnd", {
                                        date: formatDate(tenant.plan.ends_at),
                                    }),
                                },
                            ]}
                        />
                        {form.errors.starts && (
                            <Text size="xs" c="red">
                                {form.errors.starts}
                            </Text>
                        )}
                    </Stack>
                )}
                <Select
                    label={t("index.planChoice")}
                    data={plans.map((plan) => ({
                        value: plan.id,
                        label: plan.private
                            ? `${plan.name} (${plan.price}, ${t("index.privatePlan")})`
                            : `${plan.name} (${plan.price})`,
                    }))}
                    value={form.data.plan_id}
                    onChange={(value) => value && form.setData("plan_id", value)}
                    error={form.errors.plan_id}
                    allowDeselect={false}
                />
                <Stack gap={4}>
                    <Text size="sm" fw={500}>
                        {t("index.payment")}
                    </Text>
                    <SegmentedControl
                        fullWidth
                        value={form.data.status}
                        onChange={(value) => form.setData("status", value as GivenAs)}
                        data={givenAs.map((value) => ({
                            value,
                            label: t(givenAsLabels[value].labelKey),
                        }))}
                    />
                    <Text size="xs" c={form.errors.status ? "red" : "dimmed"}>
                        {form.errors.status ?? t(givenAsLabels[form.data.status].hint)}
                    </Text>
                </Stack>
                {charged && (
                    <TextInput
                        label={t("index.amount")}
                        description={t("index.amountHint", { price: chosen?.price ?? "" })}
                        placeholder={chosen?.price_plain}
                        inputMode="decimal"
                        value={form.data.amount}
                        onChange={(event) => form.setData("amount", event.currentTarget.value)}
                        error={form.errors.amount}
                    />
                )}
                <Textarea
                    label={t("index.planReason")}
                    description={t("index.planReasonHint")}
                    value={form.data.reason}
                    onChange={(event) => form.setData("reason", event.currentTarget.value)}
                    error={form.errors.reason}
                    autosize
                    minRows={2}
                    maxLength={1000}
                />
                <Group justify="flex-end">
                    <Button type="submit" loading={form.processing}>
                        {form.data.status === "awaiting_payment"
                            ? t("index.askForPayment")
                            : t("index.givePlan")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

export default function PlatformTenantsIndex(props: PageProps) {
    const { t } = useTranslation("platform");

    const [dialog, setDialog] = useState<Dialog>(null);
    const close = () => setDialog(null);
    // Looked up on every render so the drawer shows each change once the page reloads.
    const drawerTenant =
        dialog && "tenantId" in dialog
            ? props.tenants.find((tenant) => tenant.id === dialog.tenantId)
            : undefined;
    const drawerFor = (kind: "roles" | "features" | "settings" | "invitations") =>
        dialog?.kind === kind ? drawerTenant : undefined;
    const rolesTenant = drawerFor("roles");
    const featuresTenant = drawerFor("features");
    const settingsTenant = drawerFor("settings");
    const invitationsTenant = drawerFor("invitations");
    const search = useSearchField(props.filters.search, (term) =>
        visitFiltered(url.GET("/platform/tenants"), { search: term.trim() }),
    );
    const options = new Map(
        props.permission_options.map((permission) => [permission.name, permission]),
    );

    const sections: ActionSection<Tenant>[] = [
        {
            actions: [
                {
                    key: "details",
                    row: true,
                    label: t("index.editDetails"),
                    icon: <IconPencil size={16} />,
                    run: (tenant) => setDialog({ kind: "details", tenant }),
                },
                {
                    key: "invitations",
                    label: t("index.invitePeople"),
                    icon: <IconUserPlus size={16} />,
                    run: (tenant) => setDialog({ kind: "invitations", tenantId: tenant.id }),
                },
                {
                    key: "logo",
                    label: t("index.changeLogo"),
                    icon: <IconPhoto size={16} />,
                    run: (tenant) => setDialog({ kind: "logo", tenant }),
                },
                {
                    key: "plan",
                    label: t("index.changePlan"),
                    icon: <IconReceipt size={16} />,
                    run: (tenant) => setDialog({ kind: "plan", tenant }),
                },
                {
                    key: "renewal",
                    label: t("index.renewal"),
                    icon: <IconRepeat size={16} />,
                    hidden: (tenant) => !tenant.plan.ends_at,
                    run: (tenant) => setDialog({ kind: "renewal", tenant }),
                },
                {
                    key: "end-term",
                    label: t("index.endTerm"),
                    icon: <IconPlayerTrackNext size={16} />,
                    hidden: (tenant) => !props.can_end_terms || !tenant.plan.ends_at,
                    run: (tenant) => setDialog({ kind: "end-term", tenant }),
                },
                {
                    key: "permissions",
                    label: t("index.editPermissions"),
                    icon: <IconKey size={16} />,
                    run: (tenant) => setDialog({ kind: "permissions", tenant }),
                },
                {
                    key: "roles",
                    label: t("index.roles"),
                    icon: <IconShieldLock size={16} />,
                    run: (tenant) => setDialog({ kind: "roles", tenantId: tenant.id }),
                },
                {
                    key: "features",
                    label: t("index.features"),
                    icon: <IconFlag size={16} />,
                    hidden: (tenant) => tenant.features.length === 0,
                    run: (tenant) => setDialog({ kind: "features", tenantId: tenant.id }),
                },
                {
                    key: "settings",
                    label: t("index.settings"),
                    icon: <IconAdjustments size={16} />,
                    run: (tenant) => setDialog({ kind: "settings", tenantId: tenant.id }),
                },
                {
                    key: "copy",
                    label: t("index.copyFromAnotherOrganization"),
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
                    label: t("index.delete2"),
                    icon: <IconTrash size={16} />,
                    color: "red",
                    disabled: (tenant) =>
                        tenant.member_count > 0
                            ? t("index.removeItsMembersFirst")
                            : tenant.has_documents
                              ? t("index.itHasDocumentsOr")
                              : false,
                    run: deleteTenant,
                },
            ],
        },
    ];

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("index.organizationsTitle")}
                description={t("index.everyOrganizationOnThe")}
                actions={
                    <Button
                        size="sm"
                        leftSection={<IconPlus size={16} />}
                        onClick={() => setDialog({ kind: "new" })}
                    >
                        {t("index.newOrganization")}
                    </Button>
                }
            />

            <Group justify="flex-end">
                <TextInput
                    placeholder={t("index.searchByNameSlug")}
                    leftSection={<IconSearch size={16} />}
                    {...search}
                    w={{ base: "100%", sm: 280 }}
                    aria-label={t("index.searchOrganizations")}
                />
            </Group>

            <Paper withBorder radius="sm">
                <ScrollArea>
                    <Table verticalSpacing="sm" horizontalSpacing="md" miw={640}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>{t("index.organization")}</Table.Th>
                                <Table.Th>{t("index.plan")}</Table.Th>
                                <Table.Th>{t("index.allowedPermissions")}</Table.Th>
                                <Table.Th>{t("index.members")}</Table.Th>
                                <Table.Th />
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {props.tenants.map((tenant) => (
                                <Table.Tr key={tenant.id} {...rowProps(sections, tenant)}>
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
                                        <Text size="sm">{tenant.plan.name}</Text>
                                        {tenant.plan.ends_at && (
                                            <Text size="xs" c="dimmed">
                                                {t("index.planEnds", {
                                                    date: formatDate(tenant.plan.ends_at),
                                                })}
                                            </Text>
                                        )}
                                        {tenant.plan.next_plan_name ? (
                                            <Text size="xs" c="dimmed">
                                                {t("index.thenPlan", {
                                                    plan: tenant.plan.next_plan_name,
                                                })}
                                            </Text>
                                        ) : (
                                            tenant.plan.renews_automatically && (
                                                <Badge size="xs" variant="light" color="teal">
                                                    {t(
                                                        renewalLabels[tenant.plan.renewal_payment]
                                                            .badge,
                                                    )}
                                                </Badge>
                                            )
                                        )}
                                    </Table.Td>
                                    <Table.Td>
                                        <Group gap={4}>
                                            {tenant.permissions.length === 0 ? (
                                                <Text size="sm" c="dimmed">
                                                    {t("index.none")}
                                                </Text>
                                            ) : (
                                                <PermissionBadges
                                                    names={tenant.permissions}
                                                    options={options}
                                                />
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
                    <EmptyState
                        py="xl"
                        px="md"
                        icon={<IconBuilding size={32} stroke={1.5} />}
                        description={
                            props.filters.search
                                ? t("index.noOrganizationsMatchYour")
                                : t("index.noOrganizationsYet")
                        }
                    />
                )}
            </Paper>

            <Modal
                opened={dialog?.kind === "plan"}
                onClose={close}
                title={t("index.changePlanTitle", {
                    name: dialog?.kind === "plan" ? dialog.tenant.name : "",
                })}
            >
                {dialog?.kind === "plan" && (
                    <TenantPlanForm
                        key={dialog.tenant.id}
                        tenant={dialog.tenant}
                        plans={props.plan_options}
                        onDone={close}
                    />
                )}
            </Modal>

            <Modal
                opened={dialog?.kind === "end-term"}
                onClose={close}
                title={t("index.endTermTitle", {
                    name: dialog?.kind === "end-term" ? dialog.tenant.name : "",
                })}
            >
                {dialog?.kind === "end-term" && (
                    <EndTermForm key={dialog.tenant.id} tenant={dialog.tenant} onDone={close} />
                )}
            </Modal>

            <Modal
                opened={dialog?.kind === "renewal"}
                onClose={close}
                title={t("index.renewalTitle", {
                    name: dialog?.kind === "renewal" ? dialog.tenant.name : "",
                })}
            >
                {dialog?.kind === "renewal" && (
                    <RenewalForm key={dialog.tenant.id} tenant={dialog.tenant} onDone={close} />
                )}
            </Modal>

            <Modal
                opened={dialog?.kind === "permissions"}
                onClose={close}
                title={t("index.permissionsOf", {
                    name: dialog?.kind === "permissions" ? dialog.tenant.name : "",
                })}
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
                    dialog?.kind === "details"
                        ? t("index.edit2", { name: dialog.tenant.name })
                        : t("index.newOrganization")
                }
                size="lg"
            >
                {(dialog?.kind === "new" || dialog?.kind === "details") && (
                    <TenantForm
                        key={dialog.kind === "details" ? dialog.tenant.id : "new"}
                        tenant={dialog.kind === "details" ? dialog.tenant : null}
                        options={props.permission_options}
                        regions={props.tax_regions}
                        onDone={close}
                    />
                )}
            </Modal>

            <Modal
                opened={dialog?.kind === "logo"}
                onClose={close}
                title={t("index.logoOf", {
                    name: dialog?.kind === "logo" ? dialog.tenant.name : "",
                })}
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
                opened={dialog?.kind === "invitations"}
                onClose={close}
                position="right"
                size="md"
                title={t("index.inviteTo", { name: invitationsTenant?.name ?? "" })}
            >
                {invitationsTenant && (
                    <Stack gap="lg">
                        <InviteForm key={invitationsTenant.id} tenant={invitationsTenant} />
                        <Invitations invitations={invitationsTenant.invitations} platform />
                    </Stack>
                )}
            </Drawer>

            <Drawer
                opened={dialog?.kind === "roles"}
                onClose={close}
                position="right"
                size="md"
                title={t("index.rolesOf", { name: rolesTenant?.name ?? "" })}
            >
                {rolesTenant && <RolesList tenant={rolesTenant} />}
            </Drawer>

            <Drawer
                opened={dialog?.kind === "features"}
                onClose={close}
                position="right"
                size="md"
                title={t("index.featuresOf", { name: featuresTenant?.name ?? "" })}
            >
                {featuresTenant && <FeaturesList tenant={featuresTenant} />}
            </Drawer>

            <Drawer
                opened={dialog?.kind === "settings"}
                onClose={close}
                position="right"
                size="md"
                title={t("index.settingsOf", { name: settingsTenant?.name ?? "" })}
            >
                {settingsTenant && <SettingsList tenant={settingsTenant} />}
            </Drawer>

            <Modal
                opened={dialog?.kind === "copy"}
                onClose={close}
                title={t("index.copyPermissionsTo", {
                    name: dialog?.kind === "copy" ? dialog.tenant.name : "",
                })}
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
