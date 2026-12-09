import { Link, router } from "@inertiajs/react";
import {
    Anchor,
    Box,
    Drawer,
    Group,
    Pagination,
    Paper,
    ScrollArea,
    SegmentedControl,
    Stack,
    Table,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import {
    IconDownload,
    IconFileCertificate,
    IconFileText,
    IconGalaxy,
    IconInfoCircle,
    IconListCheck,
    IconPencilCheck,
    IconPlayerPlay,
    IconSearch,
    IconTrash,
} from "@tabler/icons-react";
import { useState } from "react";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import DocumentId from "@/components/DocumentId";
import PageHeader from "@/components/PageHeader";
import { WorkflowStatusBadge, WorkflowTypeBadge } from "@/components/WorkflowBadges";
import WorkflowProgress from "@/components/WorkflowProgress";
import WorkflowProperties from "@/components/WorkflowProperties";
import { openDocument, openSignedDocument } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import {
    discardWorkflow,
    startWorkflow,
    WORKFLOW_STATUSES,
    type WorkflowStatus,
} from "@/lib/workflows";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["WorkflowsPageProps"];
type Workflow = PageProps["workflows"][number];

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

function workflowActions(inspect: (workflow: Workflow) => void): ActionSection<Workflow>[] {
    return [
        {
            label: "Signed",
            hidden: (workflow) => !workflow.signed || !workflow.can.download,
            actions: [
                {
                    key: "download-signed",
                    label: "Download signed PDF",
                    icon: <IconFileCertificate size={16} />,
                    color: "teal",
                    run: (workflow) => openSignedDocument(workflow.id),
                },
            ],
        },
        {
            label: "Draft",
            hidden: (workflow) => !workflow.can.update && !workflow.can.discard,
            actions: [
                {
                    key: "continue-placement",
                    label: "Continue signature placement",
                    icon: <IconPencilCheck size={16} />,
                    hidden: (workflow) => !workflow.can.update,
                    run: (workflow) =>
                        router.visit(`/workflows/${workflow.id}/signature-placement`),
                },
                {
                    key: "start",
                    label: "Start workflow",
                    icon: <IconPlayerPlay size={16} />,
                    color: "teal",
                    hidden: (workflow) => !workflow.can.update,
                    run: async (workflow) => {
                        if (
                            await startWorkflow({ id: workflow.id, subject: `“${workflow.name}”` })
                        ) {
                            router.reload();
                        }
                    },
                },
                {
                    key: "discard",
                    label: "Discard draft",
                    icon: <IconTrash size={16} />,
                    color: "red",
                    hidden: (workflow) => !workflow.can.discard,
                    run: (workflow) =>
                        discardWorkflow({ id: workflow.id, subject: `“${workflow.name}”` }),
                },
            ],
        },
        {
            label: "Workflow",
            actions: [
                {
                    key: "approvals",
                    label: "View approvals",
                    icon: <IconListCheck size={16} />,
                    run: (workflow) => router.visit(`/workflows/${workflow.id}/approvals`),
                },
                {
                    key: "properties",
                    label: "Properties",
                    icon: <IconInfoCircle size={16} />,
                    run: inspect,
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
                    hidden: (workflow) => !workflow.can.download,
                    run: (workflow) => openDocument(workflow.document.id),
                },
            ],
        },
    ];
}

function WorkflowRow({
    workflow,
    actions,
}: {
    workflow: Workflow;
    actions: ActionSection<Workflow>[];
}) {
    return (
        <Table.Tr>
            <Table.Td>
                <Stack gap={2}>
                    <Anchor
                        component={Link}
                        href={`/workflows/${workflow.id}/approvals`}
                        size="sm"
                        fw={500}
                        lineClamp={1}
                        c="inherit"
                    >
                        {workflow.name}
                    </Anchor>
                    <Group gap={4} wrap="nowrap">
                        <IconFileText size={14} stroke={1.5} color="gray" />
                        <Text size="xs" c="dimmed" lineClamp={1}>
                            {workflow.document.original_filename}
                        </Text>
                    </Group>
                    <DocumentId id={workflow.document.id} />
                </Stack>
            </Table.Td>
            <Table.Td>
                <WorkflowTypeBadge type={workflow.type} />
            </Table.Td>
            <Table.Td>
                <WorkflowStatusBadge status={workflow.status} />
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
                    <ActionMenu item={workflow} sections={actions} label="Workflow actions" />
                </Group>
            </Table.Td>
        </Table.Tr>
    );
}

function MobileWorkflowRow({
    workflow,
    actions,
}: {
    workflow: Workflow;
    actions: ActionSection<Workflow>[];
}) {
    return (
        <Paper withBorder radius="sm" p="sm">
            <Stack gap="sm">
                <Group justify="space-between" align="flex-start" wrap="nowrap">
                    <Box style={{ minWidth: 0 }}>
                        <Anchor
                            component={Link}
                            href={`/workflows/${workflow.id}/approvals`}
                            size="sm"
                            fw={500}
                            lineClamp={2}
                            c="inherit"
                        >
                            {workflow.name}
                        </Anchor>
                        <Text size="xs" c="dimmed" lineClamp={1}>
                            {workflow.document.original_filename}
                        </Text>
                        <DocumentId id={workflow.document.id} />
                    </Box>
                    <ActionMenu item={workflow} sections={actions} label="Workflow actions" />
                </Group>

                <Group gap="xs">
                    <WorkflowStatusBadge status={workflow.status} />
                    <WorkflowTypeBadge type={workflow.type} />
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
    const [inspecting, setInspecting] = useState<Workflow | null>(null);
    const actions = workflowActions(setInspecting);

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
                description="Workflows you started, and those you sign or approve in."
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
                                        <WorkflowRow
                                            key={workflow.id}
                                            workflow={workflow}
                                            actions={actions}
                                        />
                                    ))}
                                </Table.Tbody>
                            </Table>
                        </ScrollArea>
                    </Paper>

                    <Stack gap="xs" hiddenFrom="sm">
                        {props.workflows.map((workflow) => (
                            <MobileWorkflowRow
                                key={workflow.id}
                                workflow={workflow}
                                actions={actions}
                            />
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

            <Drawer
                opened={inspecting !== null}
                onClose={() => setInspecting(null)}
                position="right"
                size="md"
                title={<Title order={4}>Properties</Title>}
            >
                {inspecting && (
                    <WorkflowProperties key={inspecting.id} workflowId={inspecting.id} />
                )}
            </Drawer>
        </Stack>
    );
}
