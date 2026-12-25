import { Link, router } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Badge,
    Button,
    Group,
    Modal,
    Paper,
    Stack,
    Text,
    Title,
} from "@mantine/core";
import {
    IconArrowDown,
    IconArrowLeft,
    IconFileInvoice,
    IconPlayerTrackNext,
    IconReceipt,
    IconRepeat,
} from "@tabler/icons-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import PageHeader from "@/components/PageHeader";
import { BillingInvoices, BillingOrders } from "@/components/PlatformBilling";
import {
    EndTermForm,
    RenewalForm,
    renewalLabels,
    TenantPlanForm,
} from "@/components/TenantPlanForms";
import UsageMeters from "@/components/UsageMeters";
import { confirm } from "@/lib/confirm";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformTenantPlanPageProps"];
type Dialog = "plan" | "renewal" | "end-term" | null;

const visit = { preserveScroll: true };

function Section({
    title,
    description,
    children,
}: {
    title: string;
    description?: string;
    children: ReactNode;
}) {
    return (
        <Stack gap="xs">
            <div>
                <Title order={4}>{title}</Title>
                {description && (
                    <Text size="xs" c="dimmed">
                        {description}
                    </Text>
                )}
            </div>
            {children}
        </Stack>
    );
}

/** One organization's plan, usage, requests and invoices, with everything a platform admin can change. */
export default function PlatformTenantPlan({
    tenant,
    billing_enabled: billingEnabled,
    term,
    plan,
    usage,
    orders,
    invoices,
    plan_options: planOptions,
    default_plan_id: defaultPlanId,
    can_end_terms: canEndTerms,
}: PageProps) {
    const { t } = useTranslation("platform");
    const { t: tCommon } = useTranslation("common");
    const [dialog, setDialog] = useState<Dialog>(null);
    const close = () => setDialog(null);
    const withPlan = { id: tenant.id, plan };
    const open = orders.filter(
        (order) => order.status === "requested" || order.status === "awaiting_payment",
    );
    const decided = orders.filter((order) => !open.includes(order));
    const onFree = plan.id === defaultPlanId;

    function issueInvoice() {
        confirm({
            title: t("billing.issueInvoice"),
            children: <Text size="sm">{t("billing.issueInvoiceHint")}</Text>,
            labels: { confirm: t("billing.issue"), cancel: tCommon("cancel") },
            onConfirm: () =>
                router.post(
                    url.POST("/platform/tenants/{tenant}/invoices", {
                        params: { path: { tenant: tenant.id } },
                    }),
                    {},
                    visit,
                ),
        });
    }

    function dropToFree() {
        if (!defaultPlanId) return;
        confirm({
            title: t("billing.dropToFree"),
            children: (
                <Text size="sm">{t("tenantPlan.dropToFreeBody", { name: tenant.name })}</Text>
            ),
            labels: { confirm: t("billing.dropToFree"), cancel: tCommon("cancel") },
            confirmProps: { color: "red" },
            onConfirm: () =>
                router.put(
                    url.PUT("/platform/tenants/{tenant}/plan", {
                        params: { path: { tenant: tenant.id } },
                    }),
                    { plan_id: defaultPlanId, status: "waived", starts: "now" },
                    visit,
                ),
        });
    }

    return (
        <Stack gap="lg">
            <Anchor component={Link} href={url.GET("/platform/tenants")} size="sm">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    {t("tenantPlan.back")}
                </Group>
            </Anchor>

            <PageHeader
                title={tenant.name}
                description={t("tenantPlan.description", { domain: tenant.domain })}
                actions={
                    <Group gap="xs">
                        {canEndTerms && plan.ends_at && (
                            <Button
                                variant="default"
                                leftSection={<IconPlayerTrackNext size={16} />}
                                onClick={() => setDialog("end-term")}
                            >
                                {t("index.endTerm")}
                            </Button>
                        )}
                        {defaultPlanId && !onFree && (
                            <Button
                                variant="default"
                                color="red"
                                leftSection={<IconArrowDown size={16} />}
                                onClick={dropToFree}
                            >
                                {t("billing.dropToFree")}
                            </Button>
                        )}
                        <Button
                            variant="default"
                            leftSection={<IconFileInvoice size={16} />}
                            onClick={issueInvoice}
                        >
                            {t("billing.issueInvoice")}
                        </Button>
                        {plan.ends_at && (
                            <Button
                                variant="default"
                                leftSection={<IconRepeat size={16} />}
                                onClick={() => setDialog("renewal")}
                            >
                                {t("index.renewal")}
                            </Button>
                        )}
                        <Button
                            leftSection={<IconReceipt size={16} />}
                            onClick={() => setDialog("plan")}
                        >
                            {t("index.changePlan")}
                        </Button>
                    </Group>
                }
            />

            {!billingEnabled && (
                <Alert variant="light" color="gray">
                    {t("tenantPlan.billingOff")}
                </Alert>
            )}

            <Paper withBorder radius="sm" p="md">
                <Stack gap="xs">
                    <Group gap="xs">
                        <Title order={3}>{term.plan_name}</Title>
                        {term.unlimited && (
                            <Badge variant="light">{t("tenantPlan.unlimited")}</Badge>
                        )}
                        {plan.ends_at && plan.renews_automatically && (
                            <Badge variant="light" color="teal">
                                {t(renewalLabels[plan.renewal_payment].badge)}
                            </Badge>
                        )}
                    </Group>
                    <Text size="sm">
                        {term.free
                            ? t("tenantPlan.free")
                            : term.interval === "year"
                              ? t("tenantPlan.perYear", { price: term.price })
                              : t("tenantPlan.perMonth", { price: term.price })}
                        {plan.renewal_price &&
                            ` · ${t("tenantPlan.renewsAt", { price: plan.renewal_price })}`}
                    </Text>
                    <Text size="sm" c="dimmed">
                        {term.ends_at
                            ? t("tenantPlan.termDates", {
                                  starts: formatDate(term.starts_at),
                                  ends: formatDate(term.ends_at),
                              })
                            : t("tenantPlan.neverEnds", { starts: formatDate(term.starts_at) })}
                    </Text>
                    {term.next_term && (
                        <Text size="sm">
                            {t(
                                term.next_term.scheduled
                                    ? "tenantPlan.nextScheduled"
                                    : term.next_term.renews
                                      ? "tenantPlan.nextRenews"
                                      : "tenantPlan.nextFree",
                                {
                                    plan: term.next_term.plan_name,
                                    price: term.next_term.price,
                                    date: formatDate(term.next_term.starts_at),
                                },
                            )}
                        </Text>
                    )}
                </Stack>
            </Paper>

            <Section title={t("tenantPlan.usage")}>
                <Paper withBorder radius="sm" p="md">
                    <Stack gap="md">
                        <UsageMeters usage={usage} />
                    </Stack>
                </Paper>
            </Section>

            <Section title={t("billing.waiting")}>
                <Paper withBorder radius="sm">
                    <BillingOrders
                        orders={open}
                        empty={t("billing.nothingWaiting")}
                        actionable
                        linkOrganization={false}
                    />
                </Paper>
            </Section>

            <Section title={t("billing.invoices")} description={t("billing.invoicesDescription")}>
                <Paper withBorder radius="sm">
                    <BillingInvoices
                        invoices={invoices}
                        defaultPlanId={defaultPlanId}
                        linkOrganization={false}
                    />
                </Paper>
            </Section>

            <Section title={t("tenantPlan.history")}>
                <Paper withBorder radius="sm">
                    <BillingOrders
                        orders={decided}
                        empty={t("billing.nothingDecided")}
                        linkOrganization={false}
                    />
                </Paper>
            </Section>

            <Modal
                opened={dialog === "plan"}
                onClose={close}
                title={t("index.changePlanTitle", { name: tenant.name })}
            >
                {dialog === "plan" && (
                    <TenantPlanForm tenant={withPlan} plans={planOptions} onDone={close} />
                )}
            </Modal>
            <Modal
                opened={dialog === "renewal"}
                onClose={close}
                title={t("index.renewalTitle", { name: tenant.name })}
            >
                {dialog === "renewal" && <RenewalForm tenant={withPlan} onDone={close} />}
            </Modal>
            <Modal
                opened={dialog === "end-term"}
                onClose={close}
                title={t("index.endTermTitle", { name: tenant.name })}
            >
                {dialog === "end-term" && <EndTermForm tenant={withPlan} onDone={close} />}
            </Modal>
        </Stack>
    );
}
