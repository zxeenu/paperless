import { Link, router } from "@inertiajs/react";
import {
    Box,
    Button,
    Drawer,
    EmptyState,
    Group,
    Pagination,
    Paper,
    ScrollArea,
    Stack,
    Table,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import {
    IconDownload,
    IconFileCertificate,
    IconGalaxy,
    IconInfoCircle,
    IconListCheck,
    IconPencilCheck,
    IconPlayerPlay,
    IconSearch,
    IconTrash,
    IconUpload,
} from "@tabler/icons-react";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection, rowProps } from "@/components/ActionMenu";
import ListFooter from "@/components/ListFooter";
import PageHeader from "@/components/PageHeader";
import {
    DeadlineBadge,
    isOverdue,
    OverdueToggle,
    WorkflowName,
    WorkflowSortSelect,
    WorkflowStatusBadge,
    WorkflowStatusFilter,
    WorkflowTypeBadge,
} from "@/components/WorkflowBadges";
import WorkflowChanges from "@/components/WorkflowChanges";
import WorkflowProgress from "@/components/WorkflowProgress";
import WorkflowProperties from "@/components/WorkflowProperties";
import { useSearchField } from "@/hooks/use-search-field";
import i18n from "@/i18n";
import { api, JSON_HEADERS } from "@/lib/api";
import { downloadDocument, downloadSignedDocument, UPLOAD_HASH } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import { url, visitFiltered } from "@/lib/url";
import {
    discardWorkflow,
    HAS_WORKFLOW_TYPES,
    startWorkflow,
    type WorkflowStatus,
} from "@/lib/workflows";
import type { components } from "@/types/api";

type WorkflowSort = components["schemas"]["WorkflowSort"];

type PageProps = components["schemas"]["WorkflowsPageProps"];
type Workflow = PageProps["workflows"][number];

function workflowActions(inspect: (workflow: Workflow) => void): ActionSection<Workflow>[] {
    return [
        {
            label: i18n.t("workflows:index.signed"),
            hidden: (workflow) => !workflow.signed || !workflow.can.download,
            actions: [
                {
                    key: "download-signed",
                    label: i18n.t("workflows:index.downloadSignedPdf"),
                    icon: <IconFileCertificate size={16} />,
                    color: "teal",
                    run: (workflow) => downloadSignedDocument(workflow.id),
                },
            ],
        },
        {
            label: i18n.t("workflows:index.draft"),
            hidden: (workflow) => !workflow.can.update && !workflow.can.discard,
            actions: [
                {
                    key: "continue-placement",
                    label: i18n.t("workflows:index.continueSignaturePlacement"),
                    icon: <IconPencilCheck size={16} />,
                    hidden: (workflow) => !workflow.can.update,
                    row: true,
                    href: (workflow) =>
                        url.GET("/workflows/{document_workflow}/signature-placement", {
                            params: { path: { document_workflow: workflow.id } },
                        }),
                },
                {
                    key: "start",
                    label: i18n.t("workflows:index.startWorkflow"),
                    icon: <IconPlayerPlay size={16} />,
                    color: "teal",
                    hidden: (workflow) => !workflow.can.update,
                    run: async (workflow) => {
                        await startWorkflow({ id: workflow.id, subject: `“${workflow.name}”` });
                    },
                },
                {
                    key: "discard",
                    label: i18n.t("workflows:index.discardDraft"),
                    icon: <IconTrash size={16} />,
                    color: "red",
                    hidden: (workflow) => !workflow.can.discard,
                    run: (workflow) =>
                        discardWorkflow({ id: workflow.id, subject: `“${workflow.name}”` }),
                },
            ],
        },
        {
            label: i18n.t("workflows:index.running"),
            hidden: (workflow) => !workflow.can.place_new_boxes,
            actions: [
                {
                    key: "place-new-boxes",
                    label: i18n.t("workflows:index.placeNewSignatoriesBoxes"),
                    icon: <IconPencilCheck size={16} />,
                    run: (workflow) =>
                        router.visit(
                            url.GET("/workflows/{document_workflow}/signature-placement", {
                                params: { path: { document_workflow: workflow.id } },
                            }),
                        ),
                },
            ],
        },
        {
            label: i18n.t("workflows:index.workflow"),
            actions: [
                {
                    key: "approvals",
                    label: i18n.t("workflows:index.viewApprovals"),
                    icon: <IconListCheck size={16} />,
                    row: true,
                    href: (workflow) =>
                        url.GET("/workflows/{document_workflow}/approvals", {
                            params: { path: { document_workflow: workflow.id } },
                        }),
                },
                {
                    key: "properties",
                    label: i18n.t("workflows:index.properties"),
                    icon: <IconInfoCircle size={16} />,
                    run: inspect,
                },
            ],
        },
        {
            label: i18n.t("workflows:index.document"),
            actions: [
                {
                    key: "download",
                    label: i18n.t("workflows:index.downloadDocument"),
                    icon: <IconDownload size={16} />,
                    hidden: (workflow) => !workflow.can.download,
                    run: (workflow) => downloadDocument(workflow.document.id),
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
    const { t } = useTranslation("workflows");

    return (
        <Table.Tr {...rowProps(actions, workflow)}>
            <Table.Td>
                <WorkflowName workflow={workflow} />
            </Table.Td>
            {HAS_WORKFLOW_TYPES && (
                <Table.Td>
                    <WorkflowTypeBadge type={workflow.type} compact />
                </Table.Td>
            )}
            <Table.Td>
                <Stack gap={4} align="flex-start">
                    <WorkflowStatusBadge status={workflow.status} />
                    <DeadlineBadge deadlineAt={workflow.deadline_at} />
                </Stack>
            </Table.Td>
            <Table.Td>
                <WorkflowProgress workflow={workflow} />
            </Table.Td>
            <Table.Td>
                <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                    {formatDate(workflow.created_at)}
                </Text>
                <Text size="xs" c="dimmed" lineClamp={1}>
                    {t("index.by", { name: workflow.created_by.name })}
                </Text>
            </Table.Td>
            <Table.Td>
                <Group justify="flex-end">
                    <ActionMenu
                        item={workflow}
                        sections={actions}
                        label={t("index.workflowActions")}
                    />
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
    const { t } = useTranslation("workflows");

    return (
        <Paper withBorder radius="sm" p="sm" {...rowProps(actions, workflow)}>
            <Stack gap="sm">
                <Group justify="space-between" align="flex-start" wrap="nowrap">
                    <Box style={{ minWidth: 0 }}>
                        <WorkflowName workflow={workflow} lineClamp={2} withIcon={false} />
                    </Box>
                </Group>

                <Group gap="xs">
                    <WorkflowStatusBadge status={workflow.status} />
                    <DeadlineBadge deadlineAt={workflow.deadline_at} />
                    <WorkflowTypeBadge type={workflow.type} />
                </Group>

                <WorkflowProgress workflow={workflow} />

                <Text size="xs" c="dimmed">
                    {t("index.createdBy", {
                        createdAt: formatDate(workflow.created_at),
                        name: workflow.created_by.name,
                    })}
                </Text>

                <ActionMenu item={workflow} sections={actions} label={t("index.workflowActions")} />
            </Stack>
        </Paper>
    );
}

export default function WorkflowsIndex(props: PageProps) {
    const { t } = useTranslation("workflows");

    const { filters } = props;
    const search = useSearchField(filters.search, (term) => applyFilters({ search: term }));
    const [inspecting, setInspecting] = useState<Workflow | null>(null);
    const actions = workflowActions(setInspecting);

    // Rows and counts refresh one workflow at a time as changes arrive, between page loads; each
    // page load starts them again from its props.
    const [workflows, setWorkflows] = useState(props.workflows);
    const [counts, setCounts] = useState(props.status_counts);
    const [loaded, setLoaded] = useState(props);
    if (loaded.workflows !== props.workflows || loaded.status_counts !== props.status_counts) {
        if (loaded.workflows !== props.workflows) setWorkflows(props.workflows);
        if (loaded.status_counts !== props.status_counts) setCounts(props.status_counts);
        setLoaded(props);
    }
    const shown = useRef(workflows);
    shown.current = workflows;

    async function refresh(workflowId: string) {
        const before = shown.current.find((workflow) => workflow.id === workflowId);
        if (!before) return;

        const { data, response } = await api.GET("/workflows/{document_workflow}/list-item", {
            params: { path: { document_workflow: workflowId } },
            headers: JSON_HEADERS,
        });
        if (!data && response.status !== 403 && response.status !== 404) return;

        const after = data ?? null;
        const stillListed =
            after !== null &&
            (!filters.status || after.status === filters.status) &&
            (!filters.overdue || isOverdue(after.deadline_at));
        setWorkflows((current) =>
            stillListed
                ? current.map((workflow) => (workflow.id === workflowId ? after : workflow))
                : current.filter((workflow) => workflow.id !== workflowId),
        );
        setInspecting((current) => (current?.id === workflowId ? after : current));
        if (after?.status !== before.status) {
            setCounts((current) => ({
                ...current,
                [before.status]: Math.max(0, current[before.status] - 1),
                ...(after ? { [after.status]: current[after.status] + 1 } : {}),
            }));
        }
    }

    const total = Object.values(counts).reduce((sum, count) => sum + count, 0);

    function applyFilters(next: {
        status?: WorkflowStatus | null;
        search?: string;
        overdue?: boolean;
        sort?: WorkflowSort;
        page?: number;
    }) {
        const status = next.status === undefined ? filters.status : next.status;
        const overdue = next.overdue ?? filters.overdue;
        const sort = next.sort ?? filters.sort;

        visitFiltered(url.GET("/workflows"), {
            status,
            search: (next.search ?? search.value).trim(),
            overdue,
            sort: sort !== "newest" ? sort : null,
            page: next.page,
        });
    }

    const filtered = Boolean(filters.status || filters.search || filters.overdue);

    return (
        <Stack gap="lg">
            <WorkflowChanges onChange={refresh} />
            <PageHeader
                title={t("index.title")}
                description={t("index.workflowsYouStartedAnd")}
                actions={
                    <Button
                        component={Link}
                        href={`${url.GET("/documents")}${UPLOAD_HASH}`}
                        size="sm"
                        variant="default"
                        leftSection={<IconUpload size={16} stroke={1.5} />}
                    >
                        {t("index.uploadADocument")}
                    </Button>
                }
            />

            <Group justify="space-between" gap="sm">
                <Group gap="sm" wrap="nowrap" maw="100%" style={{ minWidth: 0 }}>
                    <WorkflowStatusFilter
                        counts={counts}
                        value={filters.status}
                        allLabel={t("index.all", { total })}
                        onChange={(status) => applyFilters({ status })}
                    />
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
                    <TextInput
                        placeholder={t("index.searchByWorkflowOr")}
                        leftSection={<IconSearch size={16} />}
                        {...search}
                        w={{ base: "100%", sm: 280 }}
                        aria-label={t("index.searchWorkflows")}
                    />
                </Group>
            </Group>

            {workflows.length === 0 ? (
                <Paper withBorder radius="sm">
                    <EmptyState
                        py="xl"
                        px="md"
                        icon={<IconGalaxy size={32} stroke={1.5} />}
                        title={filtered ? t("index.noWorkflowsMatch") : t("index.noWorkflowsYet")}
                        description={
                            filtered
                                ? t("index.tryAnotherStatusOr")
                                : t("index.configureASignatureWorkflow")
                        }
                    />
                </Paper>
            ) : (
                <>
                    <Paper withBorder radius="sm" visibleFrom="sm">
                        <ScrollArea>
                            <Table
                                highlightOnHover
                                verticalSpacing="sm"
                                horizontalSpacing="sm"
                                miw={900}
                            >
                                <Table.Thead>
                                    <Table.Tr>
                                        <Table.Th>{t("index.workflow")}</Table.Th>
                                        {HAS_WORKFLOW_TYPES && (
                                            <Table.Th>{t("index.type")}</Table.Th>
                                        )}
                                        <Table.Th>{t("index.status")}</Table.Th>
                                        <Table.Th>{t("index.progress")}</Table.Th>
                                        <Table.Th>{t("index.created")}</Table.Th>
                                        <Table.Th w={60} />
                                    </Table.Tr>
                                </Table.Thead>
                                <Table.Tbody>
                                    {workflows.map((workflow) => (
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
                        {workflows.map((workflow) => (
                            <MobileWorkflowRow
                                key={workflow.id}
                                workflow={workflow}
                                actions={actions}
                            />
                        ))}
                    </Stack>
                </>
            )}

            <ListFooter
                label={t("count", { count: props.total })}
                page={props.current_page}
                lastPage={props.last_page}
                onChange={(page) => applyFilters({ page })}
                always
            />

            <Drawer
                opened={inspecting !== null}
                onClose={() => setInspecting(null)}
                position="right"
                size="md"
                title={<Title order={4}>{t("index.properties")}</Title>}
            >
                {inspecting && (
                    <WorkflowProperties key={inspecting.id} workflowId={inspecting.id} />
                )}
            </Drawer>
        </Stack>
    );
}
