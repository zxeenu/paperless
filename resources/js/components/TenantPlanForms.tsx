import { router, useForm } from "@inertiajs/react";
import {
    Button,
    Group,
    SegmentedControl,
    Select,
    Stack,
    Switch,
    Text,
    Textarea,
    TextInput,
} from "@mantine/core";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

/** An organization and its current term, as the platform's forms change them. */
type TenantWithPlan = { id: string; plan: components["schemas"]["PlatformTenantPlan"] };
type PlanOption = components["schemas"]["PlatformTenantsPageProps"]["plan_options"][number];

/** Ends an organization's term now or in a few days, to try renewals: locally only. */
export function EndTermForm({ tenant, onDone }: { tenant: TenantWithPlan; onDone: () => void }) {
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

export const renewalLabels = {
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
export function RenewalForm({ tenant, onDone }: { tenant: TenantWithPlan; onDone: () => void }) {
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

export function TenantPlanForm({
    tenant,
    plans,
    onDone,
}: {
    tenant: TenantWithPlan;
    plans: PlanOption[];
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
