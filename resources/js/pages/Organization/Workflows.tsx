import {
    Box,
    EmptyState,
    Group,
    Pagination,
    Paper,
    ScrollArea,
    Select,
    Stack,
    Table,
    Text,
    TextInput,
} from "@mantine/core";
import {
    IconDownload,
    IconFileCertificate,
    IconGalaxy,
    IconListCheck,
    IconSearch,
    IconTrash,
} from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection, rowProps } from "@/components/ActionMenu";
import ListFooter from "@/components/ListFooter";
import OwnerCell from "@/components/OwnerCell";
import PageHeader from "@/components/PageHeader";
import {
    DeadlineBadge,
    OverdueToggle,
    WorkflowName,
    WorkflowSortSelect,
    WorkflowStatusBadge,
    WorkflowStatusFilter,
    WorkflowTypeBadge,
} from "@/components/WorkflowBadges";
import WorkflowProgress from "@/components/WorkflowProgress";
import { useSearchField } from "@/hooks/use-search-field";
import { downloadDocument, downloadSignedDocument } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import { url, visitFiltered } from "@/lib/url";
import { discardWorkflow, type WorkflowStatus } from "@/lib/workflows";
import type { components } from "@/types/api";

type WorkflowSort = components["schemas"]["WorkflowSort"];

type PageProps = components["schemas"]["OrganizationWorkflowsPageProps"];
type Workflow = PageProps["workflows"][number];

export default function OrganizationWorkflows(props: PageProps) {
    const { t } = useTranslation("workflows");

    const { filters, status_counts: counts } = props;
    const search = useSearchField(filters.search, (term) => applyFilters({ search: term }));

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
        const overdue = next.overdue ?? filters.overdue;
        const sort = next.sort ?? filters.sort;

        visitFiltered(url.GET("/organization/workflows"), {
            status,
            owner,
            search: (next.search ?? search.value).trim(),
            overdue,
            sort: sort !== "newest" ? sort : null,
            page: next.page,
        });
    }

    const filtered = Boolean(filters.status || filters.owner || filters.search || filters.overdue);

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("workflows.title")}
                description={t("workflows.everyWorkflowInThe")}
            />

            <Group justify="space-between" gap="sm">
                <Group gap="sm" wrap="nowrap" maw="100%" style={{ minWidth: 0 }}>
                    <WorkflowStatusFilter
                        counts={counts}
                        value={filters.status}
                        allLabel={t("workflows.all", { total })}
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
                        {...search}
                        w={{ base: "100%", sm: 260 }}
                        aria-label={t("workflows.searchWorkflows")}
                    />
                </Group>
            </Group>

            {props.workflows.length === 0 ? (
                <Paper withBorder radius="sm">
                    <EmptyState
                        py="xl"
                        px="md"
                        icon={<IconGalaxy size={32} stroke={1.5} />}
                        title={
                            filtered
                                ? t("workflows.noWorkflowsMatch")
                                : t("workflows.noWorkflowsYet")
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

            <ListFooter
                label={t("count", { count: props.total })}
                page={props.current_page}
                lastPage={props.last_page}
                onChange={(page) => applyFilters({ page })}
                always
            />
        </Stack>
    );
}
