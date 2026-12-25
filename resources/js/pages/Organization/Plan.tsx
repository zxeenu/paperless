import { router, useForm } from "@inertiajs/react";
import {
    Alert,
    Badge,
    Box,
    Button,
    FileButton,
    Group,
    List,
    Loader,
    Modal,
    NumberInput,
    Paper,
    Progress,
    SegmentedControl,
    SimpleGrid,
    Stack,
    Table,
    Text,
    Textarea,
    TextInput,
    Title,
} from "@mantine/core";
import { IconUpload } from "@tabler/icons-react";
import { type FormEvent, type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import FileDropZone from "@/components/FileDropZone";
import {
    ChargeLines,
    InvoiceStatusBadge,
    OrderDescription,
    OrderStatusBadge,
    PaymentLines,
    useWorkflowType,
} from "@/components/OrderSummary";
import PageHeader from "@/components/PageHeader";
import { useProcessedUpload } from "@/hooks/use-processed-upload";
import i18n from "@/i18n";
import { api, JSON_HEADERS } from "@/lib/api";
import { confirm } from "@/lib/confirm";
import { formatBytes, formatDate } from "@/lib/format";
import { errorMessage, putToStorage } from "@/lib/uploads";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["OrganizationPlanPageProps"];
type PlanOption = PageProps["plans"][number];
type Order = PageProps["orders"][number];
type Invoice = PageProps["invoices"][number];
/** What a transfer slip pays: a request awaiting payment, or an open invoice. */
type Payable = { kind: "order"; order: Order } | { kind: "invoice"; invoice: Invoice };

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
        <Paper withBorder radius="sm" p="md">
            <Stack gap="md">
                <Box>
                    <Title order={4}>{title}</Title>
                    {description && (
                        <Text size="xs" c="dimmed">
                            {description}
                        </Text>
                    )}
                </Box>
                {children}
            </Stack>
        </Paper>
    );
}

function Meter({
    label,
    hint,
    used,
    limit,
    format = String,
}: {
    label: string;
    hint?: string;
    used: number;
    limit: number | null | undefined;
    format?: (value: number) => string;
}) {
    const { t } = useTranslation("billing");
    const share = limit ? Math.min(100, (used / limit) * 100) : 0;

    return (
        <Stack gap={4}>
            <Group justify="space-between" gap="xs">
                <Text size="sm" fw={500}>
                    {label}
                </Text>
                <Text size="sm" c="dimmed">
                    {limit != null
                        ? t("ofLimit", { used: format(used), limit: format(limit) })
                        : t("noLimit", { used: format(used) })}
                </Text>
            </Group>
            {limit != null && (
                <Progress
                    value={share}
                    color={share >= 100 ? "red" : share >= 80 ? "orange" : "teal"}
                />
            )}
            {hint && (
                <Text size="xs" c="dimmed">
                    {hint}
                </Text>
            )}
        </Stack>
    );
}

/** What moving to `plan` would do, as its button and a line under it say. */
function useChange() {
    const { t } = useTranslation("billing");

    return (plan: PlanOption) => {
        if (plan.current)
            return {
                button: t("renew", { amount: plan.amount }),
                detail: t("renewDetail"),
            };
        if (plan.free) return { button: t("switchToFree"), detail: t("switchToFreeDetail") };
        switch (plan.change) {
            case "upgrade":
                return {
                    button: t("upgrade", { amount: plan.amount }),
                    detail: t("upgradeDetail", { left: plan.days_left, whole: plan.term_days }),
                };
            case "new_term":
                return {
                    button: t("newTerm", { amount: plan.amount }),
                    detail: t("newTermDetail"),
                };
            default:
                return {
                    button: t("downgrade", { amount: plan.amount }),
                    detail: t("downgradeDetail"),
                };
        }
    };
}

type NextTerm = NonNullable<PageProps["term"]["next_term"]>;

const renewsText = {
    bill_monthly: "renewsBillMonthly",
    pay_ahead: "renewsPayAhead",
    waived: "renewsWaived",
} as const;

/** A plan's seats, storage and workflows a term. */
function PlanLimits({
    plan,
}: {
    plan: Pick<PlanOption, "max_seats" | "max_storage_bytes" | "workflows">;
}) {
    const { t } = useTranslation("billing");
    const typeLabel = useWorkflowType();

    return (
        <List size="sm" spacing={2}>
            <List.Item>
                {plan.max_seats != null
                    ? t("seatsLimit", { count: plan.max_seats })
                    : t("anySeats")}
            </List.Item>
            <List.Item>
                {plan.max_storage_bytes != null
                    ? t("storageLimit", { size: formatBytes(plan.max_storage_bytes) })
                    : t("anyStorage")}
            </List.Item>
            {plan.workflows.map((row) => (
                <List.Item key={row.workflow_type}>
                    {row.limit != null
                        ? t("workflowLimit", {
                              count: row.limit,
                              type: typeLabel(row.workflow_type),
                          })
                        : t("anyWorkflows", { type: typeLabel(row.workflow_type) })}
                </List.Item>
            ))}
            {plan.workflows.length === 0 && <List.Item>{t("noWorkflows")}</List.Item>}
        </List>
    );
}

/** What takes over when the current term ends, and whether the organization would be over it. */
function NextTermNotice({ next }: { next: NextTerm }) {
    const { t } = useTranslation("billing");
    const date = formatDate(next.starts_at);
    const over = [next.over_seats && t("seats"), next.over_storage && t("storage")].filter(Boolean);

    return (
        <Alert
            variant="light"
            color={next.scheduled || next.renews ? "blue" : "gray"}
            title={t("whenTermEnds", { date })}
            mt="xs"
        >
            <Stack gap="xs">
                <Text size="sm">
                    {next.renews
                        ? t(renewsText[next.renews], {
                              plan: next.plan_name,
                              price: next.price,
                              date,
                          })
                        : `${
                              next.scheduled
                                  ? t("nextTermScheduled", { plan: next.plan_name })
                                  : t("nextTermFallback", { plan: next.plan_name })
                          } ${
                              next.free
                                  ? t("nextTermFree")
                                  : next.interval === "year"
                                    ? t("perYear", { price: next.price })
                                    : t("perMonth", { price: next.price })
                          }`}
                </Text>
                <PlanLimits plan={next} />
                {over.length > 0 && (
                    <Text size="sm" c="orange">
                        {t("nextTermOver", { what: over.join(", ").toLowerCase() })}
                    </Text>
                )}
                {!next.scheduled && !next.renews && (
                    <Text size="xs" c="dimmed">
                        {t("nextTermKeep")}
                    </Text>
                )}
                {next.renews && (
                    <Text size="xs" c="dimmed">
                        {t("renewsStop")}
                    </Text>
                )}
            </Stack>
        </Alert>
    );
}

function PlanCard({
    plan,
    disabled,
    onChoose,
}: {
    plan: PlanOption;
    disabled: boolean;
    onChoose: () => void;
}) {
    const { t } = useTranslation("billing");
    const change = useChange()(plan);

    return (
        <Paper withBorder radius="sm" p="md">
            <Stack gap="sm" h="100%" justify="space-between">
                <Stack gap="xs">
                    <Group justify="space-between" wrap="nowrap">
                        <Text fw={600}>{plan.name}</Text>
                        {plan.current && <Badge variant="light">{t("current")}</Badge>}
                    </Group>
                    <Text size="sm">
                        {plan.interval === "year"
                            ? t("perYear", { price: plan.price })
                            : t("perMonth", { price: plan.price })}
                    </Text>
                    {plan.description && (
                        <Text size="xs" c="dimmed">
                            {plan.description}
                        </Text>
                    )}
                    <PlanLimits plan={plan} />
                </Stack>
                <Stack gap={4}>
                    <Button
                        variant={plan.change === "upgrade" ? "filled" : "default"}
                        disabled={disabled}
                        onClick={onChoose}
                    >
                        {change.button}
                    </Button>
                    <Text size="xs" c="dimmed">
                        {change.detail}
                    </Text>
                </Stack>
            </Stack>
        </Paper>
    );
}

function PlanRequestForm({ plan, onDone }: { plan: PlanOption; onDone: () => void }) {
    const { t } = useTranslation("billing");
    const change = useChange()(plan);
    const form = useForm({ kind: "plan" as const, plan_id: plan.id, note: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/organization/orders"), { ...visit, onSuccess: onDone });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Box>
                    <Text fw={500}>{change.button}</Text>
                    <Text size="sm" c="dimmed">
                        {change.detail}
                    </Text>
                </Box>
                <Textarea
                    label={t("note")}
                    placeholder={t("notePlaceholder")}
                    value={form.data.note}
                    onChange={(event) => form.setData("note", event.currentTarget.value)}
                    error={form.errors.note ?? form.errors.plan_id}
                    autosize
                    minRows={2}
                    maxLength={1000}
                />
                <Group justify="flex-end">
                    <Button type="submit" loading={form.processing}>
                        {t("sendRequest")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function PacksForm({ packs, disabled }: { packs: PageProps["packs"]; disabled: boolean }) {
    const { t } = useTranslation("billing");
    const typeLabel = useWorkflowType();
    const [quantities, setQuantities] = useState<Record<string, number>>({});
    const [note, setNote] = useState("");
    const [errors, setErrors] = useState<Record<string, string>>({});
    const chosen = packs
        .map((pack) => ({ top_up_id: pack.id, quantity: quantities[pack.id] ?? 0 }))
        .filter((pack) => pack.quantity > 0);

    function submit(event: FormEvent) {
        event.preventDefault();
        router.post(
            url.POST("/organization/orders"),
            { kind: "top_up", packs: chosen, note },
            {
                ...visit,
                onError: setErrors,
                onSuccess: () => {
                    setQuantities({});
                    setNote("");
                    setErrors({});
                },
            },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                {packs.map((pack) => (
                    <Group key={pack.id} justify="space-between" wrap="nowrap">
                        <Box>
                            <Text size="sm" fw={500}>
                                {t("pack", {
                                    count: pack.workflows,
                                    type: typeLabel(pack.workflow_type),
                                })}
                            </Text>
                            <Text size="xs" c="dimmed">
                                {t("packPrice", { price: pack.price })}
                            </Text>
                        </Box>
                        <NumberInput
                            aria-label={t("quantity")}
                            w={100}
                            min={0}
                            max={100}
                            allowDecimal={false}
                            value={quantities[pack.id] ?? 0}
                            onChange={(value) =>
                                setQuantities((current) => ({
                                    ...current,
                                    [pack.id]: Number(value) || 0,
                                }))
                            }
                            disabled={disabled}
                        />
                    </Group>
                ))}
                <Textarea
                    label={t("note")}
                    placeholder={t("notePlaceholder")}
                    value={note}
                    onChange={(event) => setNote(event.currentTarget.value)}
                    error={errors.note ?? errors.packs ?? Object.values(errors)[0]}
                    autosize
                    minRows={2}
                    maxLength={1000}
                    disabled={disabled}
                />
                <Group justify="flex-end">
                    <Button type="submit" disabled={disabled || chosen.length === 0}>
                        {t("requestPacks")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

const SLIP_TYPES = ["application/pdf", "image/png", "image/jpeg"];
const MAX_SLIP_BYTES = 10 * 1024 * 1024;

/** Whether a slip may be sent: payment is due and none waits. */
function canPay(due: boolean, payments: Order["payments"]) {
    return (
        due &&
        !payments.some(
            (payment) => payment.status === "uploading" || payment.status === "in_review",
        )
    );
}

/** Asks for somewhere to upload the slip, then sends it straight to storage. */
async function uploadSlip(payable: Payable, file: File, reference: string) {
    // Checked here for a quick answer; the server checks the file's contents either way.
    if (!SLIP_TYPES.includes(file.type) || file.size === 0 || file.size > MAX_SLIP_BYTES) {
        throw new Error(i18n.t("billing:slipMustBe"));
    }

    const body = {
        content_type: file.type,
        size_bytes: file.size,
        filename: file.name,
        reference,
    };
    const { data: upload, error } =
        payable.kind === "order"
            ? await api.POST("/organization/orders/{order}/payments", {
                  params: { path: { order: payable.order.id } },
                  headers: JSON_HEADERS,
                  body,
              })
            : await api.POST("/organization/invoices/{invoice}/payments", {
                  params: { path: { invoice: payable.invoice.id } },
                  headers: JSON_HEADERS,
                  body,
              });
    if (error || !upload) throw new Error(errorMessage(error, i18n.t("billing:slipFailed")));

    await putToStorage(upload, file, (status) => i18n.t("billing:storageUploadFailed", { status }));
}

/** Sends a transfer slip for a request or an invoice, then waits for the server to check it. */
function SlipForm({ payable, onDone }: { payable: Payable; onDone: () => void }) {
    const { t } = useTranslation("billing");
    const [reference, setReference] = useState("");
    const { state, error, notice, setError, start, listener } = useProcessedUpload({
        event: ".PaymentSlipProcessed",
        send: (file) => uploadSlip(payable, file, reference.trim()),
        failed: t("slipFailed"),
        onSaved: () => router.reload({ onSuccess: onDone }),
        rejected: t("slipRejected"),
        stillChecking: t("slipStillChecking"),
    });
    const busy = state !== "idle";

    return (
        <Stack gap="md">
            {listener}
            <Text size="sm" component="div">
                {payable.kind === "order" ? (
                    <>
                        <OrderDescription order={payable.order} />: {payable.order.total}
                    </>
                ) : (
                    `${payable.invoice.number}: ${payable.invoice.total}`
                )}
            </Text>
            <TextInput
                label={t("reference")}
                description={t("referenceHint")}
                value={reference}
                onChange={(event) => setReference(event.currentTarget.value)}
                maxLength={255}
                disabled={busy}
            />
            <FileDropZone
                p="md"
                disabled={busy}
                onFiles={([slip]) => void start(slip)}
                onRefuse={setError}
            >
                {() => (
                    <Stack align="center" gap="xs" ta="center">
                        {busy ? <Loader size="sm" /> : <IconUpload size={28} stroke={1.5} />}
                        <Text size="sm" fw={500}>
                            {state === "uploading"
                                ? t("uploadingSlip")
                                : state === "processing"
                                  ? t("checkingSlip")
                                  : t("dropSlip")}
                        </Text>
                        <Text size="xs" c="dimmed">
                            {t("slipHint")}
                        </Text>
                    </Stack>
                )}
            </FileDropZone>
            <Group justify="center">
                <FileButton
                    accept={SLIP_TYPES.join(",")}
                    onChange={(slip) => slip && void start(slip)}
                    disabled={busy}
                >
                    {(props) => (
                        <Button {...props} variant="default" disabled={busy}>
                            {t("chooseFile")}
                        </Button>
                    )}
                </FileButton>
            </Group>
            {error && (
                <Text size="sm" c="red">
                    {error}
                </Text>
            )}
            {notice && (
                <Text size="sm" c="dimmed">
                    {notice}
                </Text>
            )}
        </Stack>
    );
}

function Requests({ orders, onPay }: { orders: Order[]; onPay: (order: Order) => void }) {
    const { t } = useTranslation("billing");
    const { t: tCommon } = useTranslation("common");

    function withdraw(order: Order) {
        confirm({
            title: t("withdrawTitle"),
            children: <Text size="sm">{t("withdrawBody")}</Text>,
            labels: { confirm: t("withdraw"), cancel: tCommon("cancel") },
            confirmProps: { color: "red" },
            onConfirm: () =>
                router.delete(
                    url.DELETE("/organization/orders/{order}", {
                        params: { path: { order: order.id } },
                    }),
                    visit,
                ),
        });
    }

    if (orders.length === 0)
        return (
            <Text size="sm" c="dimmed">
                {t("noRequests")}
            </Text>
        );

    return (
        <Table.ScrollContainer minWidth={640}>
            <Table verticalSpacing="sm">
                <Table.Thead>
                    <Table.Tr>
                        <Table.Th>{t("requested")}</Table.Th>
                        <Table.Th>{t("what")}</Table.Th>
                        <Table.Th>{t("amount")}</Table.Th>
                        <Table.Th>{t("status")}</Table.Th>
                        <Table.Th />
                    </Table.Tr>
                </Table.Thead>
                <Table.Tbody>
                    {orders.map((order) => (
                        <Table.Tr key={order.id}>
                            <Table.Td>
                                <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                    {formatDate(order.created_at)}
                                </Text>
                            </Table.Td>
                            <Table.Td>
                                <Text size="sm" component="div">
                                    <OrderDescription order={order} />
                                </Text>
                                {order.note && (
                                    <Text size="xs" c="dimmed">
                                        {order.note}
                                    </Text>
                                )}
                            </Table.Td>
                            <Table.Td>
                                <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                    {order.amount}
                                </Text>
                                {order.original_amount && (
                                    <Text size="xs" c="dimmed">
                                        {t("adjustedFrom", { amount: order.original_amount })}
                                    </Text>
                                )}
                                <ChargeLines tax={order.tax} total={order.total} />
                                {order.invoice_number && (
                                    <Text size="xs" c="dimmed">
                                        {t("onInvoice", { number: order.invoice_number })}
                                    </Text>
                                )}
                            </Table.Td>
                            <Table.Td>
                                <Stack gap={4} align="flex-start">
                                    <OrderStatusBadge status={order.status} />
                                    {order.reason && (
                                        <Text size="xs" c="dimmed">
                                            {t("reason", { reason: order.reason })}
                                        </Text>
                                    )}
                                    <PaymentLines payments={order.payments} />
                                </Stack>
                            </Table.Td>
                            <Table.Td>
                                {canPay(order.status === "awaiting_payment", order.payments) && (
                                    <Button size="xs" variant="light" onClick={() => onPay(order)}>
                                        {t("uploadSlip")}
                                    </Button>
                                )}
                                {order.status === "requested" && (
                                    <Button
                                        size="xs"
                                        variant="subtle"
                                        color="red"
                                        onClick={() => withdraw(order)}
                                    >
                                        {t("withdraw")}
                                    </Button>
                                )}
                            </Table.Td>
                        </Table.Tr>
                    ))}
                </Table.Tbody>
            </Table>
        </Table.ScrollContainer>
    );
}

function Invoices({ invoices, onPay }: { invoices: Invoice[]; onPay: (invoice: Invoice) => void }) {
    const { t } = useTranslation("billing");

    if (invoices.length === 0)
        return (
            <Text size="sm" c="dimmed">
                {t("noInvoices")}
            </Text>
        );

    return (
        <Table.ScrollContainer minWidth={640}>
            <Table verticalSpacing="sm">
                <Table.Thead>
                    <Table.Tr>
                        <Table.Th>{t("invoice")}</Table.Th>
                        <Table.Th>{t("what")}</Table.Th>
                        <Table.Th>{t("total")}</Table.Th>
                        <Table.Th>{t("status")}</Table.Th>
                        <Table.Th />
                    </Table.Tr>
                </Table.Thead>
                <Table.Tbody>
                    {invoices.map((invoice) => (
                        <Table.Tr key={invoice.id}>
                            <Table.Td>
                                <Text size="sm" fw={500} style={{ whiteSpace: "nowrap" }}>
                                    {invoice.number}
                                </Text>
                                <Text size="xs" c="dimmed" style={{ whiteSpace: "nowrap" }}>
                                    {t("issuedOn", { date: formatDate(invoice.issued_at) })}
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
                                <Text size="xs" c="dimmed">
                                    {t("periodDates", {
                                        from: formatDate(invoice.period_starts_at),
                                        to: formatDate(invoice.period_ends_at),
                                    })}
                                </Text>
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
                                            {t("dueOn", { date: formatDate(invoice.due_at) })}
                                        </Text>
                                    )}
                                    {invoice.reason && (
                                        <Text size="xs" c="dimmed">
                                            {t("reason", { reason: invoice.reason })}
                                        </Text>
                                    )}
                                    <PaymentLines payments={invoice.payments} />
                                </Stack>
                            </Table.Td>
                            <Table.Td>
                                {canPay(invoice.status === "open", invoice.payments) && (
                                    <Button
                                        size="xs"
                                        variant="light"
                                        onClick={() => onPay(invoice)}
                                    >
                                        {t("uploadSlip")}
                                    </Button>
                                )}
                            </Table.Td>
                        </Table.Tr>
                    ))}
                </Table.Tbody>
            </Table>
        </Table.ScrollContainer>
    );
}

/** The organization's plan and usage, and its requests for another plan or for more workflows. */
export default function OrganizationPlan({
    term,
    usage,
    plans,
    packs,
    orders,
    plan_request_open: planRequestOpen,
    top_up_request_open: topUpRequestOpen,
    bank_details,
    invoices,
    tax,
}: PageProps) {
    const { t } = useTranslation("billing");
    const typeLabel = useWorkflowType();
    const [choosing, setChoosing] = useState<PlanOption | null>(null);
    const [paying, setPaying] = useState<Payable | null>(null);
    const due = [
        ...orders.filter((order) => order.status === "awaiting_payment"),
        ...invoices.filter((invoice) => invoice.status === "open"),
    ];
    const intervals = (["month", "year"] as const).filter((interval) =>
        plans.some((plan) => plan.interval === interval),
    );
    const [interval, setInterval] = useState(
        intervals.find((value) => value === term.interval) ?? intervals[0] ?? "month",
    );
    const shown = plans.filter((plan) => plan.interval === interval);

    return (
        <Stack gap="lg">
            <PageHeader title={t("title")} description={t("description")} />

            <Section title={t("currentPlan")}>
                <Stack gap="xs">
                    <Group gap="xs">
                        <Title order={3}>{term.plan_name}</Title>
                        {term.unlimited && <Badge variant="light">{t("unlimited")}</Badge>}
                        {term.free && !term.unlimited && (
                            <Badge variant="light" color="gray">
                                {t("free")}
                            </Badge>
                        )}
                    </Group>
                    {!term.free && (
                        <Text size="sm">
                            {term.interval === "year"
                                ? t("perYear", { price: term.price })
                                : t("perMonth", { price: term.price })}
                        </Text>
                    )}
                    {term.description && (
                        <Text size="sm" c="dimmed">
                            {term.description}
                        </Text>
                    )}
                    <Text size="sm" c="dimmed">
                        {term.ends_at
                            ? t("termDates", {
                                  starts: formatDate(term.starts_at),
                                  ends: formatDate(term.ends_at),
                              })
                            : t("neverEnds", { starts: formatDate(term.starts_at) })}
                    </Text>
                    {/* A free term just starts another; only a change, or a paid term ending, is news. */}
                    {term.next_term && (term.next_term.scheduled || !term.free) && (
                        <NextTermNotice next={term.next_term} />
                    )}
                </Stack>
            </Section>

            <Section title={t("usage")} description={t("usageDescription")}>
                <SimpleGrid cols={{ base: 1, sm: 2 }} spacing="lg">
                    <Meter
                        label={t("seats")}
                        hint={t("seatsHint")}
                        used={usage.seats.used}
                        limit={usage.seats.limit}
                    />
                    <Meter
                        label={t("storage")}
                        hint={t("storageHint")}
                        used={usage.storage_bytes.used}
                        limit={usage.storage_bytes.limit}
                        format={formatBytes}
                    />
                    {usage.workflows.map((meter) => (
                        <Meter
                            key={meter.workflow_type}
                            label={t("workflowsStarted", { type: typeLabel(meter.workflow_type) })}
                            used={meter.used}
                            limit={meter.limit}
                        />
                    ))}
                </SimpleGrid>
                <Group gap="xl">
                    <Box>
                        <Text size="xs" c="dimmed">
                            {t("uploads")}
                        </Text>
                        <Text fw={600}>{usage.uploads}</Text>
                    </Box>
                    <Box>
                        <Text size="xs" c="dimmed">
                            {t("documents")}
                        </Text>
                        <Text fw={600}>{usage.documents}</Text>
                    </Box>
                </Group>
            </Section>

            {plans.length > 0 && (
                <Section
                    title={t("changePlan")}
                    description={
                        tax
                            ? `${t("changePlanDescription")} ${t("pricesBeforeTax", { name: tax.name, rate: tax.rate })}`
                            : t("changePlanDescription")
                    }
                >
                    {planRequestOpen && (
                        <Alert variant="light" color="blue" p="xs">
                            {t("planRequestOpen")}
                        </Alert>
                    )}
                    {intervals.length > 1 && (
                        <SegmentedControl
                            w="fit-content"
                            value={interval}
                            onChange={(value) => setInterval(value as typeof interval)}
                            data={[
                                { value: "month", label: t("monthly") },
                                { value: "year", label: t("yearly") },
                            ]}
                            aria-label={t("termLength")}
                        />
                    )}
                    <SimpleGrid cols={{ base: 1, sm: 2, lg: 3 }}>
                        {shown.map((plan) => (
                            <PlanCard
                                key={plan.id}
                                plan={plan}
                                disabled={planRequestOpen}
                                onChoose={() => setChoosing(plan)}
                            />
                        ))}
                    </SimpleGrid>
                </Section>
            )}

            {packs.length > 0 && (
                <Section title={t("buyWorkflows")} description={t("buyWorkflowsDescription")}>
                    {topUpRequestOpen && (
                        <Alert variant="light" color="blue" p="xs">
                            {t("topUpRequestOpen")}
                        </Alert>
                    )}
                    <PacksForm packs={packs} disabled={topUpRequestOpen} />
                </Section>
            )}

            <Section title={t("requests")}>
                {due.length > 0 && (
                    <Alert variant="light" color="orange" title={t("paymentDue")}>
                        <Stack gap="xs">
                            <Text size="sm">
                                {bank_details
                                    ? t("paymentDueBody", {
                                          amount: due.map((charge) => charge.total).join(", "),
                                      })
                                    : t("noBankDetails")}
                            </Text>
                            {bank_details && (
                                <Text size="sm" ff="monospace" style={{ whiteSpace: "pre-wrap" }}>
                                    {bank_details}
                                </Text>
                            )}
                        </Stack>
                    </Alert>
                )}
                <Requests orders={orders} onPay={(order) => setPaying({ kind: "order", order })} />
            </Section>

            {invoices.length > 0 && (
                <Section title={t("invoices")} description={t("invoicesDescription")}>
                    <Invoices
                        invoices={invoices}
                        onPay={(invoice) => setPaying({ kind: "invoice", invoice })}
                    />
                </Section>
            )}

            <Modal opened={paying !== null} onClose={() => setPaying(null)} title={t("slipTitle")}>
                {paying && <SlipForm payable={paying} onDone={() => setPaying(null)} />}
            </Modal>

            <Modal
                opened={choosing !== null}
                onClose={() => setChoosing(null)}
                title={choosing ? t("askFor", { plan: choosing.name }) : ""}
            >
                {choosing && <PlanRequestForm plan={choosing} onDone={() => setChoosing(null)} />}
            </Modal>
        </Stack>
    );
}
