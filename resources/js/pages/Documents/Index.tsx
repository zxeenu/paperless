import { router } from "@inertiajs/react";
import { useEcho } from "@laravel/echo-react";
import {
    ActionIcon,
    Badge,
    Box,
    Button,
    Drawer,
    Group,
    Pagination,
    Paper,
    ScrollArea,
    Stack,
    Table,
    Text,
    Title,
    Tooltip,
} from "@mantine/core";
import { IconDownload, IconEdit, IconFileText, IconPlus, IconUpload } from "@tabler/icons-react";
import { useState } from "react";
import DocumentUpload from "@/components/DocumentUpload";
import ElectronicSignatureWorkflowBuilder, {
    type SignatureWorkflowDraft,
} from "@/components/ElectronicSignatureWorkflowBuilder";
import { api } from "@/lib/api";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["DocumentsPageProps"];
type Document = PageProps["documents"][number];
type WorkflowCounts = Document["workflow_counts"];

function formatDate(value: string | null): string {
    if (!value) return "—";

    return new Intl.DateTimeFormat(undefined, {
        dateStyle: "medium",
        timeStyle: "short",
    }).format(new Date(value));
}

function DocumentUploadListener({ documentId }: { documentId: string }) {
    useEcho<{ document_id: string }>(`documents.${documentId}`, ".DocumentUploaded", () => {
        router.reload();
    });

    return null;
}

function DocumentStatus({ document }: { document: Document }) {
    return (
        <Badge color={document.upload_ended ? "green" : "yellow"} variant="light" size="sm">
            {document.upload_ended ? "Uploaded" : "Uploading"}
        </Badge>
    );
}

function WorkflowSummary({ counts }: { counts: WorkflowCounts }) {
    const statuses = [
        {
            label: "Draft",
            count: counts.draft,
            color: "gray",
        },
        {
            label: "In progress",
            count: counts.pending,
            color: "blue",
        },
        {
            label: "Recall pending",
            count: counts.recall_pending,
            color: "orange",
        },
        {
            label: "Approved",
            count: counts.approved,
            color: "green",
        },
        {
            label: "Rejected",
            count: counts.rejected,
            color: "red",
        },
        {
            label: "Recalled",
            count: counts.recalled,
            color: "gray",
        },
        {
            label: "Cancelled",
            count: counts.cancelled,
            color: "gray",
        },
    ] as const;

    const populated = statuses.filter((status) => status.count > 0);

    if (populated.length === 0) {
        return (
            <Text size="xs" c="dimmed">
                No workflows
            </Text>
        );
    }

    return (
        <Group gap={5} wrap="wrap">
            {populated.map((status) => (
                <Badge key={status.label} size="sm" variant="light" color={status.color}>
                    {status.label} · {status.count}
                </Badge>
            ))}
        </Group>
    );
}

function canConfigureWorkflow(counts: WorkflowCounts): boolean {
    return (
        counts.draft === 0 &&
        counts.pending === 0 &&
        counts.recall_pending === 0 &&
        counts.approved === 0
    );
}

function DocumentConfigureButton({
    document,
    onConfigure,
}: {
    document: Document;
    onConfigure: (document: Document) => void;
}) {
    const canConfigure = canConfigureWorkflow(document.workflow_counts);

    const reason =
        document.workflow_counts.approved > 0
            ? "This document has already been approved."
            : "This document already has an ongoing workflow.";

    return (
        <Tooltip
            label={
                !document.upload_ended
                    ? "Document is still uploading."
                    : !canConfigure
                      ? reason
                      : "Configure electronic signature workflow"
            }
            withArrow
        >
            <ActionIcon
                variant="subtle"
                color="gray"
                size="lg"
                aria-label="Configure electronic signature workflow"
                disabled={!document.upload_ended || !canConfigure}
                onClick={() => onConfigure(document)}
            >
                <IconEdit size={18} stroke={1.5} />
            </ActionIcon>
        </Tooltip>
    );
}

function DocumentDownloadButton({ document }: { document: Document }) {
    const [loading, setLoading] = useState(false);

    async function download() {
        setLoading(true);

        try {
            const { data, error } = await api.GET("/documents/{document}/download-link", {
                params: {
                    path: {
                        document: document.id.toString(),
                    },
                },
            });

            if (error) {
                throw new Error("Failed to generate download URL");
            }

            window.open(data.url, "_blank", "noopener,noreferrer");
        } finally {
            setLoading(false);
        }
    }

    return (
        <Tooltip label="Download document" withArrow>
            <ActionIcon
                variant="subtle"
                color="gray"
                size="lg"
                aria-label="Download document"
                disabled={!document.upload_ended}
                loading={loading}
                onClick={download}
            >
                <IconDownload size={18} stroke={1.5} />
            </ActionIcon>
        </Tooltip>
    );
}

function DocumentActions({
    document,
    onConfigure,
}: {
    document: Document;
    onConfigure: (document: Document) => void;
}) {
    return (
        <Group gap={4} justify="flex-end" wrap="nowrap">
            <DocumentConfigureButton document={document} onConfigure={onConfigure} />
            <DocumentDownloadButton document={document} />
        </Group>
    );
}

function DocumentRow({
    document,
    onConfigure,
}: {
    document: Document;
    onConfigure: (document: Document) => void;
}) {
    return (
        <Table.Tr>
            <Table.Td>
                <Group gap="sm" wrap="nowrap">
                    <IconFileText size={20} stroke={1.5} color="gray" style={{ flexShrink: 0 }} />

                    <Stack gap={2}>
                        <Text size="sm" fw={500}>
                            {document.original_filename}
                        </Text>

                        <Text size="xs" c="dimmed">
                            {document.content_type}
                        </Text>
                    </Stack>
                </Group>
            </Table.Td>

            <Table.Td>
                <DocumentStatus document={document} />
            </Table.Td>

            <Table.Td>
                <WorkflowSummary counts={document.workflow_counts} />
            </Table.Td>

            <Table.Td>
                <Text size="sm" c="dimmed" style={{ whiteSpace: "nowrap" }}>
                    {formatDate(document.upload_started)}
                </Text>
            </Table.Td>

            <Table.Td>
                <DocumentActions document={document} onConfigure={onConfigure} />
            </Table.Td>
        </Table.Tr>
    );
}

function MobileDocumentRow({
    document,
    onConfigure,
}: {
    document: Document;
    onConfigure: (document: Document) => void;
}) {
    return (
        <Paper withBorder radius="sm" p="sm">
            <Stack gap="sm">
                <Group justify="space-between" align="flex-start" wrap="nowrap">
                    <Group gap="sm" wrap="nowrap" style={{ minWidth: 0 }}>
                        <IconFileText
                            size={22}
                            stroke={1.5}
                            color="gray"
                            style={{ flexShrink: 0 }}
                        />

                        <Box style={{ minWidth: 0 }}>
                            <Text size="sm" fw={500} lineClamp={2}>
                                {document.original_filename}
                            </Text>

                            <Text size="xs" c="dimmed" lineClamp={1}>
                                {document.content_type}
                            </Text>
                        </Box>
                    </Group>

                    <DocumentActions document={document} onConfigure={onConfigure} />
                </Group>

                <Group justify="space-between" align="center">
                    <DocumentStatus document={document} />

                    <Text size="xs" c="dimmed">
                        {formatDate(document.upload_started)}
                    </Text>
                </Group>

                <Box>
                    <Text size="xs" c="dimmed" mb={5}>
                        Workflows
                    </Text>

                    <WorkflowSummary counts={document.workflow_counts} />
                </Box>
            </Stack>
        </Paper>
    );
}

export default function Documents(props: PageProps) {
    const [uploadOpened, setUploadOpened] = useState(false);
    const [workflowDocument, setWorkflowDocument] = useState<Document | null>(null);

    function handleUploaded() {
        setUploadOpened(false);
        router.reload();
    }

    function continueToPlacement(draft: SignatureWorkflowDraft) {
        const key = `paperless:signature-workflow-draft:${draft.document.id}`;

        window.sessionStorage.setItem(
            key,
            JSON.stringify({
                workflowName: draft.workflowName,
                levels: draft.levels,
                signatories: draft.signatories,
                fields: [],
                selectedSignatory: draft.signatories[0]?.id ?? null,
            }),
        );

        setWorkflowDocument(null);
        router.visit(`/documents/${draft.document.id}/signature-placement`);
    }

    function changePage(page: number) {
        router.get(
            window.location.pathname,
            { page },
            {
                preserveState: true,
                preserveScroll: true,
                replace: true,
            },
        );
    }

    return (
        <>
            <Stack gap="lg">
                <Group justify="space-between" align="center">
                    <Stack gap={4}>
                        <Title order={2}>Documents</Title>

                        <Text size="sm" c="dimmed">
                            Manage your uploaded documents and approval workflows.
                        </Text>
                    </Stack>

                    <Button
                        size="sm"
                        variant="default"
                        radius="sm"
                        leftSection={<IconUpload size={16} stroke={1.5} />}
                        onClick={() => setUploadOpened(true)}
                    >
                        Upload
                    </Button>
                </Group>

                {props.documents.map((document) =>
                    !document.upload_ended ? (
                        <DocumentUploadListener key={document.id} documentId={document.id} />
                    ) : null,
                )}

                {props.documents.length === 0 ? (
                    <Paper withBorder radius="sm">
                        <Stack align="center" justify="center" py="xl" px="md" gap="xs">
                            <IconFileText size={32} stroke={1.5} color="gray" />

                            <Text size="sm" fw={500}>
                                No documents yet
                            </Text>

                            <Text size="xs" c="dimmed" ta="center">
                                Upload your first document to get started.
                            </Text>

                            <Button
                                size="sm"
                                variant="light"
                                color="gray"
                                leftSection={<IconPlus size={14} />}
                                mt="xs"
                                onClick={() => setUploadOpened(true)}
                            >
                                Upload document
                            </Button>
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
                                    miw={850}
                                >
                                    <Table.Thead>
                                        <Table.Tr>
                                            <Table.Th>Document</Table.Th>
                                            <Table.Th>Status</Table.Th>
                                            <Table.Th>Workflows</Table.Th>
                                            <Table.Th>Uploaded</Table.Th>
                                            <Table.Th w={80} />
                                        </Table.Tr>
                                    </Table.Thead>

                                    <Table.Tbody>
                                        {props.documents.map((document) => (
                                            <DocumentRow
                                                key={document.id}
                                                document={document}
                                                onConfigure={setWorkflowDocument}
                                            />
                                        ))}
                                    </Table.Tbody>
                                </Table>
                            </ScrollArea>
                        </Paper>

                        <Box hiddenFrom="sm">
                            <Stack gap="xs">
                                {props.documents.map((document) => (
                                    <MobileDocumentRow
                                        key={document.id}
                                        document={document}
                                        onConfigure={setWorkflowDocument}
                                    />
                                ))}
                            </Stack>
                        </Box>
                    </>
                )}

                <Group justify="space-between" align="center">
                    <Text size="xs" c="dimmed">
                        {props.total} document
                        {props.total === 1 ? "" : "s"}
                    </Text>

                    <Pagination
                        size="sm"
                        value={props.current_page}
                        total={props.last_page}
                        onChange={changePage}
                        disabled={props.last_page <= 1}
                    />
                </Group>
            </Stack>

            <Drawer
                opened={workflowDocument !== null}
                onClose={() => setWorkflowDocument(null)}
                closeOnEscape
                position="right"
                size="xl"
                title={<Title order={4}>Configure electronic signature workflow</Title>}
                closeOnClickOutside={false}
            >
                {workflowDocument && (
                    <ElectronicSignatureWorkflowBuilder
                        key={workflowDocument.id}
                        document={workflowDocument}
                        onContinue={continueToPlacement}
                    />
                )}
            </Drawer>

            <Drawer
                opened={uploadOpened}
                closeOnEscape
                onClose={() => setUploadOpened(false)}
                position="right"
                size="lg"
                title={<Title order={4}>Upload document</Title>}
            >
                <Stack gap="lg">
                    <Text size="sm" c="dimmed">
                        Select a document to upload.
                    </Text>

                    <DocumentUpload onUploaded={handleUploaded} />
                </Stack>
            </Drawer>
        </>
    );
}
