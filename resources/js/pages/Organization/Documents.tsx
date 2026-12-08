import { router } from "@inertiajs/react";
import {
    ActionIcon,
    Badge,
    Box,
    Group,
    Pagination,
    Paper,
    ScrollArea,
    Select,
    Stack,
    Table,
    Text,
    TextInput,
    Tooltip,
} from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import { IconDownload, IconFiles, IconFileText, IconSearch } from "@tabler/icons-react";
import { useState } from "react";
import OwnerCell from "@/components/OwnerCell";
import PageHeader from "@/components/PageHeader";
import WorkflowSummary from "@/components/WorkflowSummary";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { openDocument } from "@/lib/documents";
import { formatBytes, formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["OrganizationDocumentsPageProps"];
type Document = PageProps["documents"][number];

function Uploaded({ document }: { document: Document }) {
    if (!document.uploaded) {
        return (
            <Badge color="yellow" variant="light" size="sm">
                Uploading
            </Badge>
        );
    }

    return (
        <Text size="sm" style={{ whiteSpace: "nowrap" }}>
            {formatDate(document.uploaded_at)}
        </Text>
    );
}

function DownloadButton({ document, allowed }: { document: Document; allowed: boolean }) {
    if (!allowed || !document.uploaded) return null;

    return (
        <Tooltip label="Download" withArrow>
            <ActionIcon
                variant="subtle"
                color="gray"
                onClick={() => openDocument(document.id)}
                aria-label={`Download ${document.original_filename}`}
            >
                <IconDownload size={16} />
            </ActionIcon>
        </Tooltip>
    );
}

function DocumentName({ document }: { document: Document }) {
    return (
        <Group gap="sm" wrap="nowrap">
            <IconFileText size={20} stroke={1.5} color="gray" style={{ flexShrink: 0 }} />
            <Box style={{ minWidth: 0 }}>
                <Text size="sm" fw={500} lineClamp={1}>
                    {document.original_filename}
                </Text>
                <Text size="xs" c="dimmed">
                    {formatBytes(document.size_bytes)}
                </Text>
            </Box>
        </Group>
    );
}

export default function OrganizationDocuments(props: PageProps) {
    const { filters } = props;
    const { user_id: userId } = useSharedPageProps();
    const [search, setSearch] = useState(filters.search);

    // Without `documents.download_any`, people may still download what they uploaded.
    const canDownload = (document: Document) =>
        props.can_download_any || document.owner?.id === userId;

    function applyFilters(next: { owner?: string | null; search?: string; page?: number }) {
        const owner = next.owner === undefined ? filters.owner : next.owner;
        const term = (next.search ?? search).trim();

        router.get(
            "/organization/documents",
            {
                ...(owner ? { owner } : {}),
                ...(term ? { search: term } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    const searchLater = useDebouncedCallback((term: string) => applyFilters({ search: term }), 300);
    const filtered = Boolean(filters.owner || filters.search);

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Every document in the organization, and who uploaded it."
            />

            <Group justify="flex-end" gap="sm">
                <Select
                    placeholder="Everyone"
                    data={props.owners.map((owner) => ({ value: owner.id, label: owner.name }))}
                    value={filters.owner ?? null}
                    onChange={(owner) => applyFilters({ owner })}
                    searchable
                    clearable
                    w={{ base: "100%", sm: 220 }}
                    aria-label="Uploaded by"
                />
                <TextInput
                    placeholder="Search by filename"
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => {
                        setSearch(event.currentTarget.value);
                        searchLater(event.currentTarget.value);
                    }}
                    w={{ base: "100%", sm: 260 }}
                    aria-label="Search documents"
                />
            </Group>

            {props.documents.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconFiles size={32} stroke={1.5} color="gray" />
                        <Text size="sm" fw={500}>
                            {filtered ? "No documents match" : "No documents yet"}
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
                                miw={860}
                            >
                                <Table.Thead>
                                    <Table.Tr>
                                        <Table.Th>Document</Table.Th>
                                        <Table.Th>Owner</Table.Th>
                                        <Table.Th>Uploaded</Table.Th>
                                        <Table.Th>Workflows</Table.Th>
                                        <Table.Th w={60} />
                                    </Table.Tr>
                                </Table.Thead>
                                <Table.Tbody>
                                    {props.documents.map((document) => (
                                        <Table.Tr key={document.id}>
                                            <Table.Td>
                                                <DocumentName document={document} />
                                            </Table.Td>
                                            <Table.Td>
                                                <OwnerCell owner={document.owner} />
                                            </Table.Td>
                                            <Table.Td>
                                                <Uploaded document={document} />
                                            </Table.Td>
                                            <Table.Td>
                                                <WorkflowSummary
                                                    counts={document.workflow_counts}
                                                />
                                            </Table.Td>
                                            <Table.Td>
                                                <Group justify="flex-end">
                                                    <DownloadButton
                                                        document={document}
                                                        allowed={canDownload(document)}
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
                        {props.documents.map((document) => (
                            <Paper key={document.id} withBorder radius="sm" p="sm">
                                <Stack gap="sm">
                                    <Group justify="space-between" wrap="nowrap">
                                        <DocumentName document={document} />
                                        <DownloadButton
                                            document={document}
                                            allowed={canDownload(document)}
                                        />
                                    </Group>
                                    <OwnerCell owner={document.owner} />
                                    <WorkflowSummary counts={document.workflow_counts} />
                                    <Uploaded document={document} />
                                </Stack>
                            </Paper>
                        ))}
                    </Stack>
                </>
            )}

            <Group justify="space-between" align="center">
                <Text size="xs" c="dimmed">
                    {props.total} document{props.total === 1 ? "" : "s"}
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
