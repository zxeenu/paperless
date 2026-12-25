import { router } from "@inertiajs/react";
import { Button, Group, Modal, Paper, Select, Stack, Text, Title } from "@mantine/core";
import { IconFileInvoice } from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import PageHeader from "@/components/PageHeader";
import { BillingInvoices, BillingOrders } from "@/components/PlatformBilling";
import { confirm } from "@/lib/confirm";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformBillingPageProps"];

function IssueForm({
    tenants,
    onDone,
}: {
    tenants: PageProps["tenant_options"];
    onDone: () => void;
}) {
    const { t } = useTranslation("platform");
    const [tenantId, setTenantId] = useState<string | null>(null);
    const [processing, setProcessing] = useState(false);

    function submit(event: FormEvent) {
        event.preventDefault();
        if (!tenantId) return;
        router.post(
            url.POST("/platform/tenants/{tenant}/invoices", {
                params: { path: { tenant: tenantId } },
            }),
            {},
            {
                preserveScroll: true,
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onSuccess: onDone,
            },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Text size="sm">{t("billing.issueInvoiceHint")}</Text>
                <Select
                    label={t("billing.organization")}
                    required
                    searchable
                    data-autofocus
                    data={tenants.map((tenant) => ({ value: tenant.id, label: tenant.name }))}
                    value={tenantId}
                    onChange={setTenantId}
                />
                <Group justify="flex-end">
                    <Button type="submit" disabled={!tenantId} loading={processing}>
                        {t("billing.issue")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

/** Requests from every organization, to approve, bill, waive or decline, and their invoices. */
export default function PlatformBillingIndex({
    open,
    decided,
    invoices,
    tenant_options: tenantOptions,
    default_plan_id: defaultPlanId,
    can_issue_invoices: canIssueInvoices,
}: PageProps) {
    const { t } = useTranslation("platform");
    const { t: tCommon } = useTranslation("common");
    const [issuing, setIssuing] = useState(false);

    function issueAll() {
        confirm({
            title: t("billing.issueInvoices"),
            children: <Text size="sm">{t("billing.issueInvoicesBody")}</Text>,
            labels: { confirm: t("billing.issue"), cancel: tCommon("cancel") },
            onConfirm: () =>
                router.post(url.POST("/platform/invoice-runs"), {}, { preserveScroll: true }),
        });
    }

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("billing.title")}
                description={t("billing.description")}
                actions={
                    <Group gap="xs">
                        {canIssueInvoices && (
                            <Button variant="default" onClick={issueAll}>
                                {t("billing.issueInvoices")}
                            </Button>
                        )}
                        <Button
                            leftSection={<IconFileInvoice size={16} />}
                            onClick={() => setIssuing(true)}
                        >
                            {t("billing.issueInvoice")}
                        </Button>
                    </Group>
                }
            />

            <Stack gap="xs">
                <Title order={4}>{t("billing.waiting")}</Title>
                <Paper withBorder radius="sm">
                    <BillingOrders orders={open} empty={t("billing.nothingWaiting")} actionable />
                </Paper>
            </Stack>

            <Stack gap="xs">
                <div>
                    <Title order={4}>{t("billing.invoices")}</Title>
                    <Text size="xs" c="dimmed">
                        {t("billing.invoicesDescription")}
                    </Text>
                </div>
                <Paper withBorder radius="sm">
                    <BillingInvoices invoices={invoices} defaultPlanId={defaultPlanId} />
                </Paper>
            </Stack>

            <Stack gap="xs">
                <Title order={4}>{t("billing.decided")}</Title>
                <Paper withBorder radius="sm">
                    <BillingOrders orders={decided} empty={t("billing.nothingDecided")} />
                </Paper>
            </Stack>

            <Modal
                opened={issuing}
                onClose={() => setIssuing(false)}
                title={t("billing.issueInvoice")}
            >
                {issuing && <IssueForm tenants={tenantOptions} onDone={() => setIssuing(false)} />}
            </Modal>
        </Stack>
    );
}
