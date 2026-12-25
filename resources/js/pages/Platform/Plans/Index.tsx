import { router, useForm } from "@inertiajs/react";
import {
    Badge,
    Button,
    Group,
    Modal,
    MultiSelect,
    NumberInput,
    Paper,
    SegmentedControl,
    Select,
    Stack,
    Switch,
    Table,
    Text,
    Textarea,
    TextInput,
    Title,
} from "@mantine/core";
import {
    IconArchive,
    IconArchiveOff,
    IconPencil,
    IconPlus,
    IconTrash,
    IconX,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import PageHeader from "@/components/PageHeader";
import { formatBytes } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformPlansPageProps"];
type PlanItem = components["schemas"]["PlanItem"];
type PlanWorkflowItem = components["schemas"]["PlanWorkflowItem"];
type WorkflowTypeOption = components["schemas"]["WorkflowTypeOption"];
type Currency = components["schemas"]["Currency"];
type PlanInterval = components["schemas"]["PlanInterval"];

const GIGABYTE = 1024 ** 3;

/** Adds a plan, or edits one when `plan` is given. An unlimited plan only takes a name and description. */
function PlanForm({
    plan,
    currencies,
    tenants,
    onDone,
}: {
    plan: PlanItem | null;
    currencies: Currency[];
    tenants: PageProps["tenant_options"];
    onDone: () => void;
}) {
    const { t } = useTranslation("platform");
    const form = useForm({
        name: plan?.name ?? "",
        description: plan?.description ?? "",
        price: plan?.price ?? "",
        currency: plan?.currency ?? currencies[0],
        interval: plan?.interval ?? ("month" as PlanInterval),
        max_seats: plan?.max_seats ?? null,
        max_storage_bytes: plan?.max_storage_bytes ?? null,
        private: plan?.private ?? false,
        tenant_ids: plan?.tenant_ids ?? [],
    });
    const limited = !plan?.unlimited;

    function submit(event: FormEvent) {
        event.preventDefault();
        const visit = { preserveScroll: true, onSuccess: onDone };

        if (plan)
            form.patch(
                url.PATCH("/platform/plans/{plan}", { params: { path: { plan: plan.id } } }),
                visit,
            );
        else form.post(url.POST("/platform/plans"), visit);
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label={t("plans.name")}
                    required
                    data-autofocus
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <Textarea
                    label={t("plans.planDescription")}
                    autosize
                    minRows={2}
                    value={form.data.description}
                    onChange={(event) => form.setData("description", event.currentTarget.value)}
                    error={form.errors.description}
                />
                {limited && (
                    <>
                        <Group grow align="flex-start">
                            <TextInput
                                label={t("plans.price")}
                                placeholder={t("plans.pricePlaceholder")}
                                required
                                inputMode="decimal"
                                value={form.data.price}
                                onChange={(event) =>
                                    form.setData("price", event.currentTarget.value)
                                }
                                error={form.errors.price}
                            />
                            <Select
                                label={t("plans.currency")}
                                disabled={plan !== null}
                                data={currencies}
                                value={form.data.currency}
                                onChange={(value) =>
                                    value && form.setData("currency", value as Currency)
                                }
                                error={form.errors.currency}
                                allowDeselect={false}
                            />
                        </Group>
                        <Stack gap={4}>
                            <Text size="sm" fw={500}>
                                {t("plans.term")}
                            </Text>
                            <SegmentedControl
                                value={form.data.interval}
                                onChange={(value) =>
                                    form.setData("interval", value as PlanInterval)
                                }
                                data={[
                                    { value: "month", label: t("plans.monthly") },
                                    { value: "year", label: t("plans.yearly") },
                                ]}
                            />
                        </Stack>
                        <Group grow align="flex-start">
                            <NumberInput
                                label={t("plans.seats")}
                                description={t("plans.emptyForNoLimit")}
                                min={1}
                                allowDecimal={false}
                                value={form.data.max_seats ?? ""}
                                onChange={(value) =>
                                    form.setData("max_seats", value === "" ? null : Number(value))
                                }
                                error={form.errors.max_seats}
                            />
                            <NumberInput
                                label={t("plans.storageGb")}
                                description={t("plans.emptyForNoLimit")}
                                min={0.1}
                                decimalScale={1}
                                value={
                                    form.data.max_storage_bytes === null
                                        ? ""
                                        : form.data.max_storage_bytes / GIGABYTE
                                }
                                onChange={(value) =>
                                    form.setData(
                                        "max_storage_bytes",
                                        value === "" ? null : Math.round(Number(value) * GIGABYTE),
                                    )
                                }
                                error={form.errors.max_storage_bytes}
                            />
                        </Group>
                        {!plan?.is_default && (
                            <Stack gap="xs">
                                <Switch
                                    label={t("plans.private")}
                                    description={t("plans.privateHint")}
                                    checked={form.data.private}
                                    onChange={(event) =>
                                        form.setData("private", event.currentTarget.checked)
                                    }
                                    error={form.errors.private}
                                />
                                {form.data.private && (
                                    <MultiSelect
                                        label={t("plans.offeredTo")}
                                        placeholder={t("plans.chooseOrganizations")}
                                        searchable
                                        data={tenants.map((tenant) => ({
                                            value: tenant.id,
                                            label: tenant.name,
                                        }))}
                                        value={form.data.tenant_ids}
                                        onChange={(value) => form.setData("tenant_ids", value)}
                                        error={form.errors.tenant_ids}
                                    />
                                )}
                            </Stack>
                        )}
                        {plan && (
                            <Text size="xs" c="dimmed">
                                {t("plans.changesApply")} {t("plans.currencyFixed")}
                            </Text>
                        )}
                    </>
                )}
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("plans.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {plan ? t("plans.save") : t("plans.add")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

/** Adds a workflow type to a plan, or changes the limit of one it has when `workflow` is given. */
function WorkflowForm({
    plan,
    workflow,
    types,
    onDone,
}: {
    plan: PlanItem;
    workflow: PlanWorkflowItem | null;
    types: WorkflowTypeOption[];
    onDone: () => void;
}) {
    const { t } = useTranslation("platform");
    const missing = types.filter(
        (type) => !plan.workflows.some((row) => row.workflow_type === type.value),
    );
    const form = useForm({
        workflow_type: workflow?.workflow_type ?? missing[0]?.value,
        max_per_term: workflow?.max_per_term ?? (null as number | null),
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        const visit = { preserveScroll: true, onSuccess: onDone };

        if (workflow)
            form.patch(
                url.PATCH("/platform/plan-workflows/{plan_workflow}", {
                    params: { path: { plan_workflow: workflow.id } },
                }),
                visit,
            );
        else
            form.post(
                url.POST("/platform/plans/{plan}/workflows", {
                    params: { path: { plan: plan.id } },
                }),
                visit,
            );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                {!workflow && (
                    <Select
                        label={t("plans.workflowType")}
                        data={missing.map((type) => ({ value: type.value, label: type.label }))}
                        value={form.data.workflow_type}
                        onChange={(value) =>
                            value &&
                            form.setData("workflow_type", value as typeof form.data.workflow_type)
                        }
                        error={form.errors.workflow_type}
                        allowDeselect={false}
                    />
                )}
                <NumberInput
                    label={t("plans.perTerm")}
                    description={t("plans.emptyForNoLimit")}
                    min={1}
                    allowDecimal={false}
                    data-autofocus
                    value={form.data.max_per_term ?? ""}
                    onChange={(value) =>
                        form.setData("max_per_term", value === "" ? null : Number(value))
                    }
                    error={form.errors.max_per_term}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("plans.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {workflow ? t("plans.save") : t("plans.add")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

/** Puts a pack of extra workflows of one type on sale, in the plan's currency. */
function PackForm({
    workflow,
    plan,
    onDone,
}: {
    workflow: PlanWorkflowItem;
    plan: PlanItem;
    onDone: () => void;
}) {
    const { t } = useTranslation("platform");
    const form = useForm({ workflows: 10, price: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(
            url.POST("/platform/plan-workflows/{plan_workflow}/top-ups", {
                params: { path: { plan_workflow: workflow.id } },
            }),
            { preserveScroll: true, onSuccess: onDone },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Group grow align="flex-start">
                    <NumberInput
                        label={t("plans.packWorkflows")}
                        required
                        min={1}
                        allowDecimal={false}
                        data-autofocus
                        value={form.data.workflows}
                        onChange={(value) => form.setData("workflows", Number(value))}
                        error={form.errors.workflows}
                    />
                    <TextInput
                        label={t("plans.packPrice", { currency: plan.currency })}
                        required
                        inputMode="decimal"
                        value={form.data.price}
                        onChange={(event) => form.setData("price", event.currentTarget.value)}
                        error={form.errors.price}
                    />
                </Group>
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("plans.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {t("plans.add")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

type Editing =
    | { kind: "plan"; plan: PlanItem | null }
    | { kind: "workflow"; plan: PlanItem; workflow: PlanWorkflowItem | null }
    | { kind: "pack"; plan: PlanItem; workflow: PlanWorkflowItem };

function limitLabel(limit: number | null | undefined, unlimited: string) {
    return limit === null || limit === undefined ? unlimited : limit.toLocaleString();
}

function PlanCard({
    plan,
    types,
    tenants,
    onEdit,
}: {
    plan: PlanItem;
    types: WorkflowTypeOption[];
    tenants: PageProps["tenant_options"];
    onEdit: (editing: Editing) => void;
}) {
    const { t } = useTranslation("platform");
    const visit = { preserveScroll: true };
    const archive = url.POST("/platform/plans/{plan}/archive", {
        params: { path: { plan: plan.id } },
    });
    const noLimit = t("plans.noLimit");

    const planActions: ActionSection<PlanItem>[] = [
        {
            actions: [
                {
                    key: "edit",
                    label: t("plans.edit"),
                    icon: <IconPencil size={16} />,
                    run: () => onEdit({ kind: "plan", plan }),
                },
                {
                    key: "add-workflow-type",
                    label: t("plans.addWorkflowType"),
                    icon: <IconPlus size={16} />,
                    hidden: (item) => item.unlimited || item.workflows.length >= types.length,
                    run: () => onEdit({ kind: "workflow", plan, workflow: null }),
                },
            ],
        },
        {
            hidden: (item) => item.is_default,
            actions: [
                {
                    key: "restore",
                    label: t("plans.restore"),
                    icon: <IconArchiveOff size={16} />,
                    hidden: (item) => !item.archived,
                    run: () => router.delete(archive, visit),
                },
                {
                    key: "archive",
                    label: t("plans.archive"),
                    icon: <IconArchive size={16} />,
                    color: "red",
                    hidden: (item) => item.archived,
                    run: () => router.post(archive, {}, visit),
                },
            ],
        },
    ];

    const workflowActions: ActionSection<PlanWorkflowItem>[] = [
        {
            actions: [
                {
                    key: "edit-limit",
                    label: t("plans.editLimit"),
                    icon: <IconPencil size={16} />,
                    run: (workflow) => onEdit({ kind: "workflow", plan, workflow }),
                },
                {
                    key: "add-pack",
                    label: t("plans.addPack"),
                    icon: <IconPlus size={16} />,
                    run: (workflow) => onEdit({ kind: "pack", plan, workflow }),
                },
            ],
        },
        {
            label: t("plans.takeOffSale"),
            hidden: (workflow) => workflow.top_ups.length === 0,
            actions: plan.workflows.flatMap((row) =>
                row.top_ups.map((pack) => ({
                    key: `pack-${pack.id}`,
                    label: t("plans.pack", { workflows: pack.workflows, price: pack.price_label }),
                    icon: <IconX size={16} />,
                    color: "red",
                    hidden: (workflow: PlanWorkflowItem) => workflow.id !== row.id,
                    run: () =>
                        router.delete(
                            url.DELETE("/platform/plan-workflow-top-ups/{plan_workflow_top_up}", {
                                params: { path: { plan_workflow_top_up: pack.id } },
                            }),
                            visit,
                        ),
                })),
            ),
        },
        {
            actions: [
                {
                    key: "remove",
                    label: t("plans.removeWorkflowType"),
                    icon: <IconTrash size={16} />,
                    color: "red",
                    run: (workflow) =>
                        router.delete(
                            url.DELETE("/platform/plan-workflows/{plan_workflow}", {
                                params: { path: { plan_workflow: workflow.id } },
                            }),
                            visit,
                        ),
                },
            ],
        },
    ];

    return (
        <Paper withBorder radius="sm" p="md" opacity={plan.archived ? 0.7 : 1}>
            <Stack gap="sm">
                <Group justify="space-between" align="flex-start" wrap="nowrap">
                    <Stack gap={2}>
                        <Group gap="xs">
                            <Text fw={600}>{plan.name}</Text>
                            {plan.is_default && <Badge variant="light">{t("plans.default")}</Badge>}
                            {plan.unlimited && (
                                <Badge variant="light" color="grape">
                                    {t("plans.unlimited")}
                                </Badge>
                            )}
                            {plan.private && (
                                <Badge variant="light" color="orange">
                                    {t("plans.privateTo", {
                                        names:
                                            tenants
                                                .filter((tenant) =>
                                                    plan.tenant_ids.includes(tenant.id),
                                                )
                                                .map((tenant) => tenant.name)
                                                .join(", ") || t("plans.noOne"),
                                    })}
                                </Badge>
                            )}
                            {plan.archived && (
                                <Badge variant="light" color="gray">
                                    {t("plans.archived")}
                                </Badge>
                            )}
                        </Group>
                        {plan.description && (
                            <Text size="sm" c="dimmed">
                                {plan.description}
                            </Text>
                        )}
                        <Text size="sm">
                            {plan.unlimited
                                ? t("plans.unlimitedSummary")
                                : t("plans.summary", {
                                      price: plan.price_label,
                                      term:
                                          plan.interval === "year"
                                              ? t("plans.perYear")
                                              : t("plans.perMonth"),
                                      seats: limitLabel(plan.max_seats, noLimit),
                                      storage:
                                          plan.max_storage_bytes === null ||
                                          plan.max_storage_bytes === undefined
                                              ? noLimit
                                              : formatBytes(plan.max_storage_bytes),
                                  })}
                        </Text>
                        <Text size="xs" c="dimmed">
                            {t("plans.organizations", { count: plan.organizations })}
                        </Text>
                    </Stack>
                    <ActionMenu
                        item={plan}
                        sections={planActions}
                        label={t("plans.planActions", { plan: plan.name })}
                    />
                </Group>

                {!plan.unlimited && (
                    <Stack gap="xs">
                        <Text size="sm" fw={500}>
                            {t("plans.workflows")}
                        </Text>
                        {plan.workflows.length === 0 ? (
                            <Text size="sm" c="dimmed">
                                {t("plans.noWorkflows")}
                            </Text>
                        ) : (
                            <Table verticalSpacing="xs">
                                <Table.Thead>
                                    <Table.Tr>
                                        <Table.Th>{t("plans.workflowType")}</Table.Th>
                                        <Table.Th>{t("plans.perTerm")}</Table.Th>
                                        <Table.Th>{t("plans.packs")}</Table.Th>
                                        <Table.Th w={60} />
                                    </Table.Tr>
                                </Table.Thead>
                                <Table.Tbody>
                                    {plan.workflows.map((workflow) => (
                                        <Table.Tr key={workflow.id}>
                                            <Table.Td>{workflow.label}</Table.Td>
                                            <Table.Td>
                                                {limitLabel(workflow.max_per_term, noLimit)}
                                            </Table.Td>
                                            <Table.Td>
                                                <Group gap={6}>
                                                    {workflow.top_ups.length === 0 ? (
                                                        <Text size="sm" c="dimmed">
                                                            {t("plans.noPacks")}
                                                        </Text>
                                                    ) : (
                                                        workflow.top_ups.map((pack) => (
                                                            <Badge
                                                                key={pack.id}
                                                                variant="outline"
                                                                tt="none"
                                                            >
                                                                {t("plans.pack", {
                                                                    workflows: pack.workflows,
                                                                    price: pack.price_label,
                                                                })}
                                                            </Badge>
                                                        ))
                                                    )}
                                                </Group>
                                            </Table.Td>
                                            <Table.Td>
                                                <ActionMenu
                                                    item={workflow}
                                                    sections={workflowActions}
                                                    label={t("plans.workflowActions", {
                                                        type: workflow.label,
                                                    })}
                                                />
                                            </Table.Td>
                                        </Table.Tr>
                                    ))}
                                </Table.Tbody>
                            </Table>
                        )}
                    </Stack>
                )}
            </Stack>
        </Paper>
    );
}

export default function PlatformPlansIndex({
    plans,
    workflow_types,
    currencies,
    tenant_options,
}: PageProps) {
    const { t } = useTranslation("platform");
    const [editing, setEditing] = useState<Editing | null>(null);
    const close = () => setEditing(null);
    const groups = [
        {
            key: "month",
            label: t("plans.monthlyPlans"),
            plans: plans.filter((plan) => !plan.unlimited && plan.interval === "month"),
        },
        {
            key: "year",
            label: t("plans.yearlyPlans"),
            plans: plans.filter((plan) => !plan.unlimited && plan.interval === "year"),
        },
        {
            key: "never",
            label: t("plans.neverEndingPlans"),
            plans: plans.filter((plan) => plan.unlimited || !plan.interval),
        },
    ];

    const title =
        editing?.kind === "plan"
            ? editing.plan
                ? t("plans.editPlan", { plan: editing.plan.name })
                : t("plans.addPlan")
            : editing?.kind === "workflow"
              ? editing.workflow
                  ? t("plans.editLimitOf", { type: editing.workflow.label })
                  : t("plans.addWorkflowType")
              : editing?.kind === "pack"
                ? t("plans.addPackTo", { type: editing.workflow.label, plan: editing.plan.name })
                : "";

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("plans.title")}
                description={t("plans.description")}
                actions={
                    <Button
                        leftSection={<IconPlus size={16} />}
                        onClick={() => setEditing({ kind: "plan", plan: null })}
                    >
                        {t("plans.addPlan")}
                    </Button>
                }
            />

            {groups.map(
                (group) =>
                    group.plans.length > 0 && (
                        <Stack key={group.key} gap="sm">
                            <Title order={4}>{group.label}</Title>
                            {group.plans.map((plan) => (
                                <PlanCard
                                    key={plan.id}
                                    plan={plan}
                                    types={workflow_types}
                                    tenants={tenant_options}
                                    onEdit={setEditing}
                                />
                            ))}
                        </Stack>
                    ),
            )}

            <Modal opened={editing !== null} onClose={close} title={title} size="lg">
                {editing?.kind === "plan" && (
                    <PlanForm
                        plan={editing.plan}
                        currencies={currencies}
                        tenants={tenant_options}
                        onDone={close}
                    />
                )}
                {editing?.kind === "workflow" && (
                    <WorkflowForm
                        plan={editing.plan}
                        workflow={editing.workflow}
                        types={workflow_types}
                        onDone={close}
                    />
                )}
                {editing?.kind === "pack" && (
                    <PackForm plan={editing.plan} workflow={editing.workflow} onDone={close} />
                )}
            </Modal>
        </Stack>
    );
}
