import { router } from "@inertiajs/react";
import {
    Badge,
    Box,
    Group,
    Pagination,
    Paper,
    Progress,
    ScrollArea,
    SegmentedControl,
    Stack,
    Table,
    Text,
    TextInput,
} from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import {
    IconDownload,
    IconFileText,
    IconGalaxy,
    IconPencilCheck,
    IconPlayerPlay,
    IconSearch,
    IconSignature,
} from "@tabler/icons-react";
import { useState } from "react";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import PageHeader from "@/components/PageHeader";
import { api } from "@/lib/api";
import { formatDate } from "@/lib/format";
import {
    startWorkflow,
    WORKFLOW_STATUSES,
    WORKFLOW_TYPES,
    type WorkflowStatus,
    type WorkflowType,
} from "@/lib/workflows";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["WorkflowsPageProps"];
type Workflow = PageProps["workflows"][number];

const TYPE_ICONS: Record<WorkflowType, typeof IconSignature> = {
    electronic_signature: IconSignature,
};

// The filter tabs, in the order a workflow moves through them.
const STATUS_FILTERS: WorkflowStatus[] = [
    "draft",
    "pending",
    "recall_pending",
    "approved",
    "rejected",
    "recalled",
    "cancelled",
];

function TypeBadge({ type }: { type: WorkflowType }) {
    const Icon = TYPE_ICONS[type];

    return (
        <Badge variant="outline" color="gray" size="sm" leftSection={<Icon size={12} />}>
            {WORKFLOW_TYPES[type].label}
        </Badge>
    );
}

function StatusBadge({ status }: { status: WorkflowStatus }) {
    const { label, color } = WORKFLOW_STATUSES[status];

    return (
        <Badge variant="light" color={color} size="sm">
            {label}
        </Badge>
    );
}

function WorkflowProgress({ workflow }: { workflow: Workflow }) {
    const { status, signatory_count: signatories, approved_count: approved } = workflow;

    if (status === "draft") {
        return (
            <Text size="sm" c="dimmed">
                Not started · {workflow.level_count}{" "}
                {workflow.level_count === 1 ? "level" : "levels"}
            </Text>
        );
    }

    if (status === "approved") {
        return (
            <Text size="sm" c="dimmed">
                Completed {formatDate(workflow.completed_at)}
            </Text>
        );
    }

    return (
        <Stack gap={4} miw={160}>
            <Text size="sm" lineClamp={1}>
                {workflow.current_level !== null && workflow.current_level !== undefined
                    ? `Level ${workflow.current_level} of ${workflow.level_count}`
                    : "—"}
                {workflow.current_level_name && (
                    <Text span size="sm" c="dimmed">
                        {" "}
                        · {workflow.current_level_name}
                    </Text>
                )}
            </Text>
            <Group gap="xs" wrap="nowrap">
                <Progress
                    value={signatories ? (approved / signatories) * 100 : 0}
                    size="sm"
                    radius="xl"
                    style={{ flex: 1 }}
                />
                <Text size="xs" c="dimmed" style={{ whiteSpace: "nowrap" }}>
                    {approved}/{signatories} signed
                </Text>
            </Group>
        </Stack>
    );
}

async function downloadDocument(workflow: Workflow) {
    const { data, error } = await api.GET("/documents/{document}/download-link", {
        params: { path: { document: workflow.document.id } },
    });

    if (error || !data) {
        throw new Error("The download link could not be generated.");
    }

    window.open(data.url, "_blank", "noopener,noreferrer");
}

const workflowActions: ActionSection<Workflow>[] = [
    {
        label: "Draft",
        hidden: (workflow) => workflow.status !== "draft",
        actions: [
            {
                key: "continue-placement",
                label: "Continue signature placement",
                icon: <IconPencilCheck size={16} />,
                run: (workflow) => router.visit(`/workflows/${workflow.id}/signature-placement`),
            },
            {
                key: "start",
                label: "Start workflow",
                icon: <IconPlayerPlay size={16} />,
                color: "teal",
                run: async (workflow) => {
                    if (await startWorkflow({ id: workflow.id, subject: `“${workflow.name}”` })) {
                        router.reload();
                    }
                },
            },
        ],
    },
    {
        label: "Document",
        actions: [
            {
                key: "download",
                label: "Download document",
                icon: <IconDownload size={16} />,
                run: downloadDocument,
            },
        ],
    },
];

function WorkflowRow({ workflow }: { workflow: Workflow }) {
    return (
        <Table.Tr>
            <Table.Td>
                <Stack gap={2}>
                    <Text size="sm" fw={500} lineClamp={1}>
                        {workflow.name}
                    </Text>
                    <Group gap={4} wrap="nowrap">
                        <IconFileText size={14} stroke={1.5} color="gray" />
                        <Text size="xs" c="dimmed" lineClamp={1}>
                            {workflow.document.original_filename}
                        </Text>
                    </Group>
                </Stack>
            </Table.Td>
            <Table.Td>
                <TypeBadge type={workflow.type} />
            </Table.Td>
            <Table.Td>
                <StatusBadge status={workflow.status} />
            </Table.Td>
            <Table.Td>
                <WorkflowProgress workflow={workflow} />
            </Table.Td>
            <Table.Td>
                <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                    {formatDate(workflow.created_at)}
                </Text>
                <Text size="xs" c="dimmed" lineClamp={1}>
                    by {workflow.created_by.name}
                </Text>
            </Table.Td>
            <Table.Td>
                <Group justify="flex-end">
                    <ActionMenu
                        item={workflow}
                        sections={workflowActions}
                        label="Workflow actions"
                    />
                </Group>
            </Table.Td>
        </Table.Tr>
    );
}

function MobileWorkflowRow({ workflow }: { workflow: Workflow }) {
    return (
        <Paper withBorder radius="sm" p="sm">
            <Stack gap="sm">
                <Group justify="space-between" align="flex-start" wrap="nowrap">
                    <Box style={{ minWidth: 0 }}>
                        <Text size="sm" fw={500} lineClamp={2}>
                            {workflow.name}
                        </Text>
                        <Text size="xs" c="dimmed" lineClamp={1}>
                            {workflow.document.original_filename}
                        </Text>
                    </Box>
                    <ActionMenu
                        item={workflow}
                        sections={workflowActions}
                        label="Workflow actions"
                    />
                </Group>

                <Group gap="xs">
                    <StatusBadge status={workflow.status} />
                    <TypeBadge type={workflow.type} />
                </Group>

                <WorkflowProgress workflow={workflow} />

                <Text size="xs" c="dimmed">
                    Created {formatDate(workflow.created_at)} by {workflow.created_by.name}
                </Text>
            </Stack>
        </Paper>
    );
}

export default function WorkflowsIndex(props: PageProps) {
    const { filters, status_counts: counts } = props;
    const [search, setSearch] = useState(filters.search);

    const total = Object.values(counts).reduce((sum, count) => sum + count, 0);

    function applyFilters(next: {
        status?: WorkflowStatus | null;
        search?: string;
        page?: number;
    }) {
        const status = next.status === undefined ? filters.status : next.status;
        const term = (next.search ?? search).trim();

        router.get(
            "/workflows",
            {
                ...(status ? { status } : {}),
                ...(term ? { search: term } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    const searchLater = useDebouncedCallback((term: string) => applyFilters({ search: term }), 300);

    const statusOptions = [
        { value: "all", label: `All · ${total}` },
        ...STATUS_FILTERS.filter((status) => counts[status] > 0 || status === filters.status).map(
            (status) => ({
                value: status,
                label: `${WORKFLOW_STATUSES[status].label} · ${counts[status]}`,
            }),
        ),
    ];

    const filtered = Boolean(filters.status || filters.search);

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Track every approval and signature workflow in your organization."
            />

            <Group justify="space-between" gap="sm">
                <ScrollArea type="never" maw="100%">
                    <SegmentedControl
                        value={filters.status ?? "all"}
                        onChange={(value) =>
                            applyFilters({
                                status: value === "all" ? null : (value as WorkflowStatus),
                            })
                        }
                        data={statusOptions}
                    />
                </ScrollArea>

                <TextInput
                    placeholder="Search by workflow or document"
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => {
                        setSearch(event.currentTarget.value);
                        searchLater(event.currentTarget.value);
                    }}
                    w={{ base: "100%", sm: 280 }}
                    aria-label="Search workflows"
                />
            </Group>

            {props.workflows.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconGalaxy size={32} stroke={1.5} color="gray" />
                        <Text size="sm" fw={500}>
                            {filtered ? "No workflows match" : "No workflows yet"}
                        </Text>
                        <Text size="xs" c="dimmed" ta="center">
                            {filtered
                                ? "Try another status or search term."
                                : "Configure a signature workflow from the documents list to get started."}
                        </Text>
                    </Stack>
                </Paper>
            ) : (
                <>
                    <Paper withBorder radius="sm" visibleFrom="sm">
                        <ScrollArea>
                            <Table
                                highlightOnHover
                                verticalSpacing="sm"
                                horizontalSpacing="md"
                                miw={900}
                            >
                                <Table.Thead>
                                    <Table.Tr>
                                        <Table.Th>Workflow</Table.Th>
                                        <Table.Th>Type</Table.Th>
                                        <Table.Th>Status</Table.Th>
                                        <Table.Th>Progress</Table.Th>
                                        <Table.Th>Created</Table.Th>
                                        <Table.Th w={60} />
                                    </Table.Tr>
                                </Table.Thead>
                                <Table.Tbody>
                                    {props.workflows.map((workflow) => (
                                        <WorkflowRow key={workflow.id} workflow={workflow} />
                                    ))}
                                </Table.Tbody>
                            </Table>
                        </ScrollArea>
                    </Paper>

                    <Stack gap="xs" hiddenFrom="sm">
                        {props.workflows.map((workflow) => (
                            <MobileWorkflowRow key={workflow.id} workflow={workflow} />
                        ))}
                    </Stack>
                </>
            )}

            <Group justify="space-between" align="center">
                <Text size="xs" c="dimmed">
                    {props.total} workflow{props.total === 1 ? "" : "s"}
                </Text>
                <Pagination
                    size="sm"
                    value={props.current_page}
                    total={props.last_page}
                    onChange={(page) => applyFilters({ page })}
                    disabled={props.last_page <= 1}
                />
            </Group>
        </Stack>
    );
}
