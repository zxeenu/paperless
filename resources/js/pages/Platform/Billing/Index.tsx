import { router, useForm } from "@inertiajs/react";
import {
    Anchor,
    Button,
    EmptyState,
    Group,
    Modal,
    Paper,
    ScrollArea,
    Select,
    Stack,
    Table,
    Text,
    Textarea,
    TextInput,
    Title,
} from "@mantine/core";
import {
    IconArrowDown,
    IconCash,
    IconCheck,
    IconFileInvoice,
    IconGift,
    IconReceipt,
    IconX,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import {
    ChargeLines,
    InvoiceStatusBadge,
    OrderDescription,
    OrderStatusBadge,
    PaymentLines,
} from "@/components/OrderSummary";
import PageHeader from "@/components/PageHeader";
import { confirm } from "@/lib/confirm";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformBillingPageProps"];
type Order = PageProps["open"][number];
type Payment = Order["payments"][number];
type Invoice = PageProps["invoices"][number];
type Decision = "active_unpaid" | "waived" | "awaiting_payment" | "paid" | "declined";

const decisionLabels = {
    active_unpaid: "billing.approveMonthly",
    waived: "billing.approveWaived",
    awaiting_payment: "billing.askForPayment",
    paid: "billing.markPaid",
    declined: "billing.decline",
} as const;

function DecisionForm({
    order,
    decision,
    onDone,
}: {
    order: Order;
    decision: Decision;
    onDone: () => void;
}) {
    const { t } = useTranslation("platform");
    const form = useForm({ status: decision, reason: "", amount: "" });
    const charges =
        decision === "active_unpaid" || decision === "awaiting_payment" || decision === "paid";

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(
            url.POST("/platform/orders/{order}/decision", {
                params: { path: { order: order.id } },
            }),
            { preserveScroll: true, onSuccess: onDone },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Text size="sm" component="div">
                    {order.tenant_name}: <OrderDescription order={order} />
                </Text>
                {charges && (
                    <TextInput
                        label={t("billing.adjustAmount")}
                        description={t("billing.adjustAmountHint", { amount: order.amount })}
                        placeholder={order.amount}
                        value={form.data.amount}
                        onChange={(event) => form.setData("amount", event.currentTarget.value)}
                        error={form.errors.amount}
                    />
                )}
                <Textarea
                    label={t("billing.reason")}
                    description={
                        decision === "declined"
                            ? t("billing.reasonRequired")
                            : t("billing.reasonOptional")
                    }
                    value={form.data.reason}
                    onChange={(event) => form.setData("reason", event.currentTarget.value)}
                    error={form.errors.reason ?? form.errors.status}
                    required={decision === "declined"}
                    autosize
                    minRows={2}
                    maxLength={1000}
                />
                <Group justify="flex-end">
                    <Button
                        type="submit"
                        color={decision === "declined" ? "red" : undefined}
                        loading={form.processing}
                    >
                        {t(decisionLabels[decision])}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function ReviewForm({
    payment,
    approved,
    invoice,
    onDone,
}: {
    payment: Payment;
    approved: boolean;
    /** Set when the slip pays an invoice rather than a request. */
    invoice?: boolean;
    onDone: () => void;
}) {
    const { t } = useTranslation("platform");
    const form = useForm({ approved, reason: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(
            url.POST("/platform/payments/{payment}/review", {
                params: { path: { payment: payment.id } },
            }),
            { preserveScroll: true, onSuccess: onDone },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Text size="sm">
                    {approved
                        ? t(invoice ? "billing.approveInvoiceHint" : "billing.approvePaymentHint", {
                              amount: payment.amount,
                          })
                        : t("billing.rejectSlipHint")}
                </Text>
                {!approved && (
                    <Textarea
                        label={t("billing.reason")}
                        description={t("billing.reasonRequired")}
                        value={form.data.reason}
                        onChange={(event) => form.setData("reason", event.currentTarget.value)}
                        error={form.errors.reason}
                        required
                        autosize
                        minRows={2}
                        maxLength={1000}
                    />
                )}
                <Group justify="flex-end">
                    <Button
                        type="submit"
                        color={approved ? undefined : "red"}
                        loading={form.processing}
                    >
                        {approved ? t("billing.approvePayment") : t("billing.rejectSlip")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function Orders({
    orders,
    empty,
    sections,
}: {
    orders: Order[];
    empty: string;
    sections?: ActionSection<Order>[];
}) {
    const { t } = useTranslation("platform");

    if (orders.length === 0)
        return (
            <EmptyState
                py="xl"
                px="md"
                icon={<IconReceipt size={32} stroke={1.5} />}
                description={empty}
            />
        );

    return (
        <ScrollArea>
            <Table verticalSpacing="sm" horizontalSpacing="md" miw={760}>
                <Table.Thead>
                    <Table.Tr>
                        <Table.Th>{t("billing.organization")}</Table.Th>
                        <Table.Th>{t("billing.what")}</Table.Th>
                        <Table.Th>{t("billing.amount")}</Table.Th>
                        <Table.Th>{t("billing.status")}</Table.Th>
                        {sections && <Table.Th w={60} />}
                    </Table.Tr>
                </Table.Thead>
                <Table.Tbody>
                    {orders.map((order) => (
                        <Table.Tr key={order.id}>
                            <Table.Td>
                                <Text size="sm" fw={500}>
                                    {order.tenant_name}
                                </Text>
                                <Text size="xs" c="dimmed">
                                    {formatDate(order.created_at)}
                                    {order.requested_by &&
                                        ` · ${t("billing.by", { name: order.requested_by })}`}
                                </Text>
                            </Table.Td>
                            <Table.Td>
                                <Text size="sm" component="div">
                                    <OrderDescription order={order} />
                                </Text>
                                {order.note && (
                                    <Text size="xs" c="dimmed">
                                        {t("billing.note", { note: order.note })}
                                    </Text>
                                )}
                            </Table.Td>
                            <Table.Td>
                                <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                    {order.amount}
                                </Text>
                                {order.original_amount && (
                                    <Text size="xs" c="dimmed" td="line-through">
                                        {order.original_amount}
                                    </Text>
                                )}
                                <ChargeLines tax={order.tax} total={order.total} />
                                {order.invoice_number && (
                                    <Text size="xs" c="dimmed">
                                        {t("billing.onInvoice", { number: order.invoice_number })}
                                    </Text>
                                )}
                            </Table.Td>
                            <Table.Td>
                                <Stack gap={4} align="flex-start">
                                    <OrderStatusBadge status={order.status} />
                                    {order.decided_by && order.decided_at && (
                                        <Text size="xs" c="dimmed">
                                            {t("billing.decidedBy", {
                                                name: order.decided_by,
                                                date: formatDate(order.decided_at),
                                            })}
                                        </Text>
                                    )}
                                    {order.reason && (
                                        <Text size="xs" c="dimmed">
                                            {order.reason}
                                        </Text>
                                    )}
                                    <PaymentLines payments={order.payments} slipLink={slipLink} />
                                </Stack>
                            </Table.Td>
                            {sections && (
                                <Table.Td>
                                    <Group justify="flex-end">
                                        <ActionMenu item={order} sections={sections} />
                                    </Group>
                                </Table.Td>
                            )}
                        </Table.Tr>
                    ))}
                </Table.Tbody>
            </Table>
        </ScrollArea>
    );
}

function slipLink(payment: Payment, name: string) {
    return (
        <Anchor
            size="xs"
            href={url.GET("/platform/payments/{payment}/slip", {
                params: { path: { payment: payment.id } },
            })}
        >
            {name}
        </Anchor>
    );
}

function SettleForm({
    invoice,
    status,
    onDone,
}: {
    invoice: Invoice;
    status: "paid" | "void";
    onDone: () => void;
}) {
    const { t } = useTranslation("platform");
    const form = useForm({ status, reason: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(
            url.POST("/platform/invoices/{invoice}/settlement", {
                params: { path: { invoice: invoice.id } },
            }),
            { preserveScroll: true, onSuccess: onDone },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Text size="sm">
                    {status === "paid"
                        ? t("billing.markInvoicePaidHint", { number: invoice.number })
                        : t("billing.voidInvoiceHint", { number: invoice.number })}
                </Text>
                {status === "void" && (
                    <Textarea
                        label={t("billing.reason")}
                        description={t("billing.reasonRequired")}
                        value={form.data.reason}
                        onChange={(event) => form.setData("reason", event.currentTarget.value)}
                        error={form.errors.reason ?? form.errors.status}
                        required
                        autosize
                        minRows={2}
                        maxLength={1000}
                    />
                )}
                <Group justify="flex-end">
                    <Button
                        type="submit"
                        color={status === "void" ? "red" : undefined}
                        loading={form.processing}
                    >
                        {status === "paid" ? t("billing.markPaid") : t("billing.voidInvoice")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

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

function Invoices({
    invoices,
    sections,
}: {
    invoices: Invoice[];
    sections: ActionSection<Invoice>[];
}) {
    const { t } = useTranslation("platform");

    if (invoices.length === 0)
        return (
            <EmptyState
                py="xl"
                px="md"
                icon={<IconFileInvoice size={32} stroke={1.5} />}
                description={t("billing.noInvoices")}
            />
        );

    return (
        <ScrollArea>
            <Table verticalSpacing="sm" horizontalSpacing="md" miw={760}>
                <Table.Thead>
                    <Table.Tr>
                        <Table.Th>{t("billing.invoice")}</Table.Th>
                        <Table.Th>{t("billing.what")}</Table.Th>
                        <Table.Th>{t("billing.total")}</Table.Th>
                        <Table.Th>{t("billing.status")}</Table.Th>
                        <Table.Th w={60} />
                    </Table.Tr>
                </Table.Thead>
                <Table.Tbody>
                    {invoices.map((invoice) => (
                        <Table.Tr key={invoice.id}>
                            <Table.Td>
                                <Text size="sm" fw={500}>
                                    {invoice.tenant_name}
                                </Text>
                                <Text size="xs" c="dimmed" style={{ whiteSpace: "nowrap" }}>
                                    {invoice.number} · {formatDate(invoice.issued_at)}
                                </Text>
                            </Table.Td>
                            <Table.Td>
                                <Stack gap={0}>
                                    {invoice.lines.map((line) => (
                                        <Text key={line.order_id} size="sm">
                                            {line.description}: {line.amount}
                                        </Text>
                                    ))}
                                </Stack>
                            </Table.Td>
                            <Table.Td>
                                <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                    {invoice.subtotal}
                                </Text>
                                <ChargeLines tax={invoice.tax} total={invoice.total} />
                            </Table.Td>
                            <Table.Td>
                                <Stack gap={4} align="flex-start">
                                    <InvoiceStatusBadge invoice={invoice} />
                                    {invoice.status === "open" && (
                                        <Text size="xs" c="dimmed">
                                            {formatDate(invoice.due_at)}
                                        </Text>
                                    )}
                                    {invoice.reason && (
                                        <Text size="xs" c="dimmed">
                                            {invoice.reason}
                                        </Text>
                                    )}
                                    <PaymentLines payments={invoice.payments} slipLink={slipLink} />
                                </Stack>
                            </Table.Td>
                            <Table.Td>
                                <Group justify="flex-end">
                                    <ActionMenu item={invoice} sections={sections} />
                                </Group>
                            </Table.Td>
                        </Table.Tr>
                    ))}
                </Table.Tbody>
            </Table>
        </ScrollArea>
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
    const [deciding, setDeciding] = useState<{ order: Order; decision: Decision } | null>(null);
    const [reviewing, setReviewing] = useState<{
        payment: Payment;
        approved: boolean;
        invoice?: boolean;
    } | null>(null);
    const [settling, setSettling] = useState<{ invoice: Invoice; status: "paid" | "void" } | null>(
        null,
    );
    const [issuing, setIssuing] = useState(false);
    const inReview = (order: Order) =>
        order.payments.find((payment) => payment.status === "in_review");
    const review = (approved: boolean) => (order: Order) => {
        const payment = inReview(order);
        if (payment) setReviewing({ payment, approved });
    };
    const decide = (decision: Decision) => (order: Order) => setDeciding({ order, decision });
    const waiting = (order: Order) => order.status !== "requested";
    const unpaid = (order: Order) => order.status !== "awaiting_payment";

    const invoiceInReview = (invoice: Invoice) =>
        invoice.payments.find((payment) => payment.status === "in_review");
    const reviewInvoice = (approved: boolean) => (invoice: Invoice) => {
        const payment = invoiceInReview(invoice);
        if (payment) setReviewing({ payment, approved, invoice: true });
    };
    const settled = (invoice: Invoice) => invoice.status !== "open";

    function dropToFree(invoice: Invoice) {
        if (!defaultPlanId) return;
        confirm({
            title: t("billing.dropToFree"),
            children: (
                <Text size="sm">{t("billing.dropToFreeBody", { name: invoice.tenant_name })}</Text>
            ),
            labels: { confirm: t("billing.dropToFree"), cancel: tCommon("cancel") },
            confirmProps: { color: "red" },
            onConfirm: () =>
                router.put(
                    url.PUT("/platform/tenants/{tenant}/plan", {
                        params: { path: { tenant: invoice.tenant_id } },
                    }),
                    {
                        plan_id: defaultPlanId,
                        status: "waived",
                        starts: "now",
                        reason: t("billing.dropToFreeReason", { number: invoice.number }),
                    },
                    { preserveScroll: true },
                ),
        });
    }

    function issueAll() {
        confirm({
            title: t("billing.issueInvoices"),
            children: <Text size="sm">{t("billing.issueInvoicesBody")}</Text>,
            labels: { confirm: t("billing.issue"), cancel: tCommon("cancel") },
            onConfirm: () =>
                router.post(url.POST("/platform/invoice-runs"), {}, { preserveScroll: true }),
        });
    }

    const invoiceSections: ActionSection<Invoice>[] = [
        {
            label: t("billing.slip"),
            hidden: (invoice) => !invoiceInReview(invoice),
            actions: [
                {
                    key: "approve-slip",
                    label: t("billing.approvePayment"),
                    icon: <IconCheck size={16} />,
                    run: reviewInvoice(true),
                },
                {
                    key: "reject-slip",
                    label: t("billing.rejectSlip"),
                    icon: <IconX size={16} />,
                    color: "red",
                    run: reviewInvoice(false),
                },
            ],
        },
        {
            hidden: settled,
            actions: [
                {
                    key: "paid",
                    label: t("billing.markPaid"),
                    icon: <IconCash size={16} />,
                    run: (invoice) => setSettling({ invoice, status: "paid" }),
                },
                {
                    key: "drop",
                    label: t("billing.dropToFree"),
                    icon: <IconArrowDown size={16} />,
                    hidden: () => !defaultPlanId,
                    run: dropToFree,
                },
            ],
        },
        {
            hidden: settled,
            actions: [
                {
                    key: "void",
                    label: t("billing.voidInvoice"),
                    icon: <IconX size={16} />,
                    color: "red",
                    run: (invoice) => setSettling({ invoice, status: "void" }),
                },
            ],
        },
    ];

    const sections: ActionSection<Order>[] = [
        {
            label: t("billing.slip"),
            hidden: (order) => !inReview(order),
            actions: [
                {
                    key: "approve-slip",
                    label: t("billing.approvePayment"),
                    icon: <IconCheck size={16} />,
                    run: review(true),
                },
                {
                    key: "reject-slip",
                    label: t("billing.rejectSlip"),
                    icon: <IconX size={16} />,
                    color: "red",
                    run: review(false),
                },
            ],
        },
        {
            actions: [
                {
                    key: "monthly",
                    label: t("billing.approveMonthly"),
                    icon: <IconCheck size={16} />,
                    hidden: waiting,
                    run: decide("active_unpaid"),
                },
                {
                    key: "pay-now",
                    label: t("billing.askForPayment"),
                    icon: <IconCash size={16} />,
                    hidden: waiting,
                    run: decide("awaiting_payment"),
                },
                {
                    key: "paid",
                    label: t("billing.markPaid"),
                    icon: <IconCash size={16} />,
                    hidden: unpaid,
                    run: decide("paid"),
                },
                {
                    key: "waive",
                    label: t("billing.approveWaived"),
                    icon: <IconGift size={16} />,
                    run: decide("waived"),
                },
            ],
        },
        {
            actions: [
                {
                    key: "decline",
                    label: t("billing.decline"),
                    icon: <IconX size={16} />,
                    color: "red",
                    run: decide("declined"),
                },
            ],
        },
    ];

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
                    <Orders orders={open} empty={t("billing.nothingWaiting")} sections={sections} />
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
                    <Invoices invoices={invoices} sections={invoiceSections} />
                </Paper>
            </Stack>

            <Stack gap="xs">
                <Title order={4}>{t("billing.decided")}</Title>
                <Paper withBorder radius="sm">
                    <Orders orders={decided} empty={t("billing.nothingDecided")} />
                </Paper>
            </Stack>

            <Modal
                opened={reviewing !== null}
                onClose={() => setReviewing(null)}
                title={reviewing?.approved ? t("billing.approvePayment") : t("billing.rejectSlip")}
            >
                {reviewing && (
                    <ReviewForm
                        key={reviewing.payment.id}
                        payment={reviewing.payment}
                        approved={reviewing.approved}
                        invoice={reviewing.invoice}
                        onDone={() => setReviewing(null)}
                    />
                )}
            </Modal>

            <Modal
                opened={settling !== null}
                onClose={() => setSettling(null)}
                title={
                    settling?.status === "void" ? t("billing.voidInvoice") : t("billing.markPaid")
                }
            >
                {settling && (
                    <SettleForm
                        key={`${settling.invoice.id}-${settling.status}`}
                        invoice={settling.invoice}
                        status={settling.status}
                        onDone={() => setSettling(null)}
                    />
                )}
            </Modal>

            <Modal
                opened={issuing}
                onClose={() => setIssuing(false)}
                title={t("billing.issueInvoice")}
            >
                {issuing && <IssueForm tenants={tenantOptions} onDone={() => setIssuing(false)} />}
            </Modal>

            <Modal
                opened={deciding !== null}
                onClose={() => setDeciding(null)}
                title={deciding ? t(decisionLabels[deciding.decision]) : ""}
            >
                {deciding && (
                    <DecisionForm
                        key={`${deciding.order.id}-${deciding.decision}`}
                        order={deciding.order}
                        decision={deciding.decision}
                        onDone={() => setDeciding(null)}
                    />
                )}
            </Modal>
        </Stack>
    );
}
