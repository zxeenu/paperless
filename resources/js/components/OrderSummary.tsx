import { Badge, Group, Stack, Text } from "@mantine/core";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type Order = components["schemas"]["OrderSummary"];
type WorkflowType = components["schemas"]["WorkflowType"];
type OrderStatus = components["schemas"]["OrderStatus"];
type Payment = Order["payments"][number];
type Invoice = components["schemas"]["InvoiceSummary"];
type Tax = components["schemas"]["TaxSummary"];

const paymentColors: Record<Payment["status"], string> = {
    uploading: "gray",
    in_review: "blue",
    approved: "teal",
    rejected: "red",
};

const statusColors: Record<OrderStatus, string> = {
    requested: "blue",
    awaiting_payment: "orange",
    active_unpaid: "teal",
    paid: "teal",
    waived: "teal",
    declined: "red",
    cancelled: "gray",
};

const invoiceColors: Record<Invoice["status"] | "overdue", string> = {
    open: "orange",
    overdue: "red",
    paid: "teal",
    void: "gray",
};

/** A workflow type's name. */
export function useWorkflowType() {
    const { t } = useTranslation("workflows");
    const labels: Record<WorkflowType, string> = {
        electronic_signature: t("workflows.electronicSignature"),
    };

    return (type: WorkflowType) => labels[type];
}

/** What a request asks for, in the reader's language. */
export function OrderDescription({ order }: { order: Order }) {
    const { t } = useTranslation("billing");
    const typeLabel = useWorkflowType();

    if (order.kind === "plan" && order.plan_change)
        return <>{t(`planOrder.${order.plan_change}`, { plan: order.plan_name ?? "" })}</>;

    return (
        <Stack gap={0}>
            {order.lines.map((line) => (
                <span key={line.description}>
                    {line.workflow_type
                        ? t("packLine", {
                              quantity: line.quantity,
                              count: line.workflows ?? 0,
                              type: typeLabel(line.workflow_type),
                          })
                        : line.description}
                </span>
            ))}
        </Stack>
    );
}

/** Where a request stands. */
export function OrderStatusBadge({ status }: { status: OrderStatus }) {
    const { t } = useTranslation("billing");

    return (
        <Badge variant="light" color={statusColors[status]}>
            {t(`statuses.${status}`)}
        </Badge>
    );
}

/** A request's payments: each slip sent or payment recorded, with where it stands. */
export function PaymentLines({
    payments,
    slipLink,
}: {
    payments: Payment[];
    /** Shows the slip's name as a link, for platform admins. */
    slipLink?: (payment: Payment, name: string) => ReactNode;
}) {
    const { t } = useTranslation("billing");

    return (
        <Stack gap={4}>
            {payments.map((payment) => {
                const name = payment.filename ?? "";
                const date = formatDate(payment.created_at);

                return (
                    <Stack key={payment.id} gap={0}>
                        <Group gap={6} wrap="nowrap">
                            <Badge size="xs" variant="light" color={paymentColors[payment.status]}>
                                {t(`paymentStatuses.${payment.status}`)}
                            </Badge>
                            <Text size="xs" c="dimmed">
                                {payment.provider === "manual" ? (
                                    t("recordedPayment", { date })
                                ) : (
                                    <>
                                        {slipLink ? slipLink(payment, name) : name}
                                        {`, ${date}`}
                                    </>
                                )}
                                {payment.reference && ` · ${payment.reference}`}
                            </Text>
                        </Group>
                        {payment.reason && (
                            <Text size="xs" c="red">
                                {t("reason", { reason: payment.reason })}
                            </Text>
                        )}
                    </Stack>
                );
            })}
        </Stack>
    );
}

/** The tax on a charge and its total, under its amount. */
export function ChargeLines({ tax, total }: { tax?: Tax | null; total: string }) {
    const { t } = useTranslation("billing");

    if (!tax) return null;

    return (
        <>
            <Text size="xs" c="dimmed" style={{ whiteSpace: "nowrap" }}>
                {t("taxLine", { name: tax.name, rate: tax.rate, amount: tax.amount })}
            </Text>
            <Text size="xs" fw={500} style={{ whiteSpace: "nowrap" }}>
                {t("totalLine", { amount: total })}
            </Text>
        </>
    );
}

/** Where an invoice stands: open ones past their due date show as overdue. */
export function InvoiceStatusBadge({ invoice }: { invoice: Pick<Invoice, "status" | "overdue"> }) {
    const { t } = useTranslation("billing");
    const status = invoice.overdue ? "overdue" : invoice.status;

    return (
        <Badge variant="light" color={invoiceColors[status]}>
            {t(`invoiceStatuses.${status}`)}
        </Badge>
    );
}
