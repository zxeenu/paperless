import { useForm } from "@inertiajs/react";
import {
    Anchor,
    Button,
    EmptyState,
    Group,
    Modal,
    Paper,
    ScrollArea,
    Stack,
    Table,
    Text,
    Textarea,
    TextInput,
    Title,
} from "@mantine/core";
import { IconCash, IconCheck, IconGift, IconReceipt, IconX } from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import { OrderDescription, OrderStatusBadge, PaymentLines } from "@/components/OrderSummary";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformBillingPageProps"];
type Order = PageProps["open"][number];
type Payment = Order["payments"][number];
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
    onDone,
}: {
    payment: Payment;
    approved: boolean;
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
                        ? t("billing.approvePaymentHint", { amount: payment.amount })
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
                                    <PaymentLines
                                        payments={order.payments}
                                        slipLink={(payment, name) => (
                                            <Anchor
                                                size="xs"
                                                href={url.GET("/platform/payments/{payment}/slip", {
                                                    params: { path: { payment: payment.id } },
                                                })}
                                            >
                                                {name}
                                            </Anchor>
                                        )}
                                    />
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

/** Requests from every organization, to approve, bill, waive or decline. */
export default function PlatformBillingIndex({ open, decided }: PageProps) {
    const { t } = useTranslation("platform");
    const [deciding, setDeciding] = useState<{ order: Order; decision: Decision } | null>(null);
    const [reviewing, setReviewing] = useState<{ payment: Payment; approved: boolean } | null>(
        null,
    );
    const inReview = (order: Order) =>
        order.payments.find((payment) => payment.status === "in_review");
    const review = (approved: boolean) => (order: Order) => {
        const payment = inReview(order);
        if (payment) setReviewing({ payment, approved });
    };
    const decide = (decision: Decision) => (order: Order) => setDeciding({ order, decision });
    const waiting = (order: Order) => order.status !== "requested";
    const unpaid = (order: Order) => order.status !== "awaiting_payment";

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
            <PageHeader title={t("billing.title")} description={t("billing.description")} />

            <Stack gap="xs">
                <Title order={4}>{t("billing.waiting")}</Title>
                <Paper withBorder radius="sm">
                    <Orders orders={open} empty={t("billing.nothingWaiting")} sections={sections} />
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
                        onDone={() => setReviewing(null)}
                    />
                )}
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
