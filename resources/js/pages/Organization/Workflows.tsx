import { Link, router } from "@inertiajs/react";
import {
    Anchor,
    Box,
    Group,
    Pagination,
    Paper,
    ScrollArea,
    SegmentedControl,
    Select,
    Stack,
    Table,
    Text,
    TextInput,
} from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import {
    IconDownload,
    IconFileCertificate,
    IconFileText,
    IconGalaxy,
    IconListCheck,
    IconSearch,
    IconTrash,
} from "@tabler/icons-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection, rowProps } from "@/components/ActionMenu";
import DocumentId from "@/components/DocumentId";
import OwnerCell from "@/components/OwnerCell";
import PageHeader from "@/components/PageHeader";
import {
    DeadlineBadge,
    OverdueToggle,
    WorkflowSortSelect,
    WorkflowStatusBadge,
    WorkflowTypeBadge,
} from "@/components/WorkflowBadges";
import WorkflowProgress from "@/components/WorkflowProgress";
import { downloadDocument, downloadSignedDocument } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import { discardWorkflow, WORKFLOW_STATUSES, type WorkflowStatus } from "@/lib/workflows";
import type { components } from "@/types/api";

type WorkflowSort = components["schemas"]["WorkflowSort"];

type PageProps = components["schemas"]["OrganizationWorkflowsPageProps"];
type Workflow = PageProps["workflows"][number];

const STATUS_FILTERS: WorkflowStatus[] = [
    "draft",
    "pending",
    "recall_pending",
    "approved",
    "rejected",
    "recalled",
    "cancelled",
];

function WorkflowName({ workflow }: { workflow: Workflow }) {
    return (
        <Stack gap={2}>
            <Anchor
                component={Link}
                href={url.GET("/workflows/{document_workflow}/approvals", {
                    params: { path: { document_workflow: workflow.id } },
                })}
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
    );
}

export default function OrganizationWorkflows(props: PageProps) {
    const { t } = useTranslation("workflows");

    const { filters, status_counts: counts } = props;
    const [search, setSearch] = useState(filters.search);

    const total = Object.values(counts).reduce((sum, count) => sum + count, 0);

    // Drafts belong to their creator, so editing and starting stay on the creator's own
    // Workflows page; only discarding is offered here, to anyone allowed to discard any draft.
    const actions: ActionSection<Workflow>[] = [
        {
            label: t("workflows.signed"),
            hidden: (workflow) => !workflow.signed || !workflow.can.download,
            actions: [
                {
                    key: "download-signed",
                    label: t("workflows.downloadSignedPdf"),
                    icon: <IconFileCertificate size={16} />,
                    color: "teal",
                    run: (workflow) => downloadSignedDocument(workflow.id),
                },
            ],
        },
        {
            actions: [
                {
                    key: "approvals",
                    label: t("workflows.viewApprovals"),
                    icon: <IconListCheck size={16} />,
                    row: true,
                    href: (workflow) =>
                        url.GET("/workflows/{document_workflow}/approvals", {
                            params: { path: { document_workflow: workflow.id } },
                        }),
                },
                {
                    key: "download",
                    label: t("workflows.downloadDocument"),
                    icon: <IconDownload size={16} />,
                    hidden: (workflow) => !workflow.can.download,
                    run: (workflow) => downloadDocument(workflow.document.id),
                },
            ],
        },
        {
            label: t("workflows.draft"),
            hidden: (workflow) => !workflow.can.discard,
            actions: [
                {
                    key: "discard",
                    label: t("workflows.discardDraft"),
                    icon: <IconTrash size={16} />,
                    color: "red",
                    run: (workflow) =>
                        discardWorkflow({ id: workflow.id, subject: `“${workflow.name}”` }),
                },
            ],
        },
    ];

    function applyFilters(next: {
        status?: WorkflowStatus | null;
        owner?: string | null;
        search?: string;
        overdue?: boolean;
        sort?: WorkflowSort;
        page?: number;
    }) {
        const status = next.status === undefined ? filters.status : next.status;
        const owner = next.owner === undefined ? filters.owner : next.owner;
        const term = (next.search ?? search).trim();
        const overdue = next.overdue ?? filters.overdue;
        const sort = next.sort ?? filters.sort;

        router.get(
            url.GET("/organization/workflows"),
            {
                ...(status ? { status } : {}),
                ...(owner ? { owner } : {}),
                ...(term ? { search: term } : {}),
                ...(overdue ? { overdue: true } : {}),
                ...(sort !== "newest" ? { sort } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    const searchLater = useDebouncedCallback((term: string) => applyFilters({ search: term }), 300);

    const statusOptions = [
        { value: "all", label: t("workflows.all", { total }) },
        ...STATUS_FILTERS.filter((status) => counts[status] > 0 || status === filters.status).map(
            (status) => ({
                value: status,
                label: `${WORKFLOW_STATUSES[status].label} · ${counts[status]}`,
            }),
        ),
    ];

    const filtered = Boolean(filters.status || filters.owner || filters.search || filters.overdue);

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("workflows.title")}
                description={t("workflows.everyWorkflowInThe")}
            />

            <Group justify="space-between" gap="sm">
                <Group gap="sm" wrap="nowrap" maw="100%" style={{ minWidth: 0 }}>
                    <ScrollArea type="never" style={{ minWidth: 0 }}>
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
                    <OverdueToggle
                        count={props.overdue_count}
                        checked={filters.overdue}
                        onChange={(overdue) => applyFilters({ overdue })}
                    />
                </Group>

                <Group gap="sm" w={{ base: "100%", md: "auto" }}>
                    <WorkflowSortSelect
                        value={filters.sort}
                        onChange={(sort) => applyFilters({ sort })}
                    />
                    <Select
                        placeholder={t("workflows.everyone")}
                        data={props.owners.map((owner) => ({ value: owner.id, label: owner.name }))}
                        value={filters.owner ?? null}
                        onChange={(owner) => applyFilters({ owner })}
                        searchable
                        clearable
                        w={{ base: "100%", sm: 200 }}
                        aria-label={t("workflows.startedBy")}
                    />
                    <TextInput
                        placeholder={t("workflows.searchByWorkflowOr")}
                        leftSection={<IconSearch size={16} />}
                        value={search}
                        onChange={(event) => {
                            setSearch(event.currentTarget.value);
                            searchLater(event.currentTarget.value);
                        }}
                        w={{ base: "100%", sm: 260 }}
                        aria-label={t("workflows.searchWorkflows")}
                    />
                </Group>
            </Group>

            {props.workflows.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconGalaxy size={32} stroke={1.5} color="gray" />
                        <Text size="sm" fw={500}>
                            {filtered
                                ? t("workflows.noWorkflowsMatch")
                                : t("workflows.noWorkflowsYet")}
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
                                miw={1000}
                            >
                                <Table.Thead>
                                    <Table.Tr>
                                        <Table.Th>{t("workflows.owner")}</Table.Th>
                                        <Table.Th>{t("workflows.workflow")}</Table.Th>
                                        <Table.Th>{t("workflows.status")}</Table.Th>
                                        <Table.Th>{t("workflows.progress")}</Table.Th>
                                        <Table.Th>{t("workflows.created")}</Table.Th>
                                        <Table.Th w={60} />
                                    </Table.Tr>
                                </Table.Thead>
                                <Table.Tbody>
                                    {props.workflows.map((workflow) => (
                                        <Table.Tr
                                            key={workflow.id}
                                            {...rowProps(actions, workflow)}
                                        >
                                            <Table.Td>
                                                <OwnerCell owner={workflow.owner} />
                                            </Table.Td>
                                            <Table.Td>
                                                <WorkflowName workflow={workflow} />
                                            </Table.Td>
                                            <Table.Td>
                                                <Stack gap={4} align="flex-start">
                                                    <WorkflowStatusBadge status={workflow.status} />
                                                    <DeadlineBadge
                                                        deadlineAt={workflow.deadline_at}
                                                    />
                                                    <WorkflowTypeBadge type={workflow.type} />
                                                </Stack>
                                            </Table.Td>
                                            <Table.Td>
                                                <WorkflowProgress workflow={workflow} />
                                            </Table.Td>
                                            <Table.Td>
                                                <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                                    {formatDate(workflow.created_at)}
                                                </Text>
                                            </Table.Td>
                                            <Table.Td>
                                                <Group justify="flex-end">
                                                    <ActionMenu
                                                        item={workflow}
                                                        sections={actions}
                                                        label={t("workflows.workflowActions")}
                                                    />
                                                </Group>
                                            </Table.Td>
                                        </Table.Tr>
                                    ))}
                                </Table.Tbody>
                            </Table>
                        </ScrollArea>
                    </Paper>

                    <Stack gap="xs" hiddenFrom="sm">
                        {props.workflows.map((workflow) => (
                            <Paper
                                key={workflow.id}
                                withBorder
                                radius="sm"
                                p="sm"
                                {...rowProps(actions, workflow)}
                            >
                                <Stack gap="sm">
                                    <Group justify="space-between" align="flex-start" wrap="nowrap">
                                        <Box style={{ minWidth: 0 }}>
                                            <WorkflowName workflow={workflow} />
                                        </Box>
                                        <ActionMenu
                                            item={workflow}
                                            sections={actions}
                                            label={t("workflows.workflowActions")}
                                        />
                                    </Group>
                                    <OwnerCell owner={workflow.owner} />
                                    <Group gap="xs">
                                        <WorkflowStatusBadge status={workflow.status} />
                                        <DeadlineBadge deadlineAt={workflow.deadline_at} />
                                        <WorkflowTypeBadge type={workflow.type} />
                                    </Group>
                                    <WorkflowProgress workflow={workflow} />
                                </Stack>
                            </Paper>
                        ))}
                    </Stack>
                </>
            )}

            <Group justify="space-between" align="center">
                <Text size="xs" c="dimmed">
                    {t("count", { count: props.total })}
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
