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

function formatDate(value: string | null): string {
    if (!value) return "—";

    return new Intl.DateTimeFormat(undefined, {
        dateStyle: "medium",
        timeStyle: "short",
    }).format(new Date(value));
}

function DocumentUploadListener({ documentId }: { documentId: string }) {
    useEcho<{ document_id: number }>(`documents.${documentId}`, ".DocumentUploaded", () => {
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
                    <IconFileText size={18} stroke={1.5} color="gray" style={{ flexShrink: 0 }} />

                    <Text size="sm" fw={500}>
                        {document.original_filename}
                    </Text>
                </Group>
            </Table.Td>

            <Table.Td>
                <Text size="sm" c="dimmed">
                    {document.content_type}
                </Text>
            </Table.Td>

            <Table.Td>
                <Text size="sm" c="dimmed">
                    {formatDate(document.upload_started)}
                </Text>
            </Table.Td>

            <Table.Td>
                <DocumentStatus document={document} />
            </Table.Td>

            <Table.Td>
                <Group gap={4} justify="flex-end" wrap="nowrap">
                    <ActionIcon
                        variant="subtle"
                        color="gray"
                        size="lg"
                        aria-label="Configure electronic signature workflow"
                        disabled={!document.upload_ended}
                        onClick={() => onConfigure(document)}
                    >
                        <IconEdit size={18} stroke={1.5} />
                    </ActionIcon>
                    <DocumentDownloadButton document={document} />
                </Group>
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
            <Group justify="space-between" align="center" wrap="nowrap">
                <Group gap="sm" wrap="nowrap" style={{ minWidth: 0 }}>
                    <IconFileText size={20} stroke={1.5} color="gray" style={{ flexShrink: 0 }} />

                    <Box style={{ minWidth: 0 }}>
                        <Text size="sm" fw={500} lineClamp={1}>
                            {document.original_filename}
                        </Text>

                        <Text size="xs" c="dimmed" lineClamp={1}>
                            {document.content_type}
                        </Text>
                    </Box>
                </Group>

                <Group gap={4} wrap="nowrap">
                    <ActionIcon
                        variant="subtle"
                        color="gray"
                        size="lg"
                        aria-label="Configure electronic signature workflow"
                        disabled={!document.upload_ended}
                        onClick={() => onConfigure(document)}
                    >
                        <IconEdit size={18} stroke={1.5} />
                    </ActionIcon>
                    <DocumentDownloadButton document={document} />
                </Group>
            </Group>

            <Group justify="space-between" mt="sm" align="center">
                <DocumentStatus document={document} />

                <Text size="xs" c="dimmed">
                    {formatDate(document.upload_started)}
                </Text>
            </Group>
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
                            Manage your uploaded documents.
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
                        {/* Desktop table */}
                        <Paper withBorder radius="sm" visibleFrom="sm">
                            <ScrollArea>
                                <Table
                                    highlightOnHover
                                    verticalSpacing="sm"
                                    horizontalSpacing="md"
                                    miw={700}
                                >
                                    <Table.Thead>
                                        <Table.Tr>
                                            <Table.Th>Filename</Table.Th>
                                            <Table.Th>Type</Table.Th>
                                            <Table.Th>Uploaded</Table.Th>
                                            <Table.Th>Status</Table.Th>
                                            <Table.Th w={60} />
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

                        {/* Mobile document list */}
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
                position="right"
                size="xl"
                title="Configure electronic signature workflow"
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
                onClose={() => setUploadOpened(false)}
                position="right"
                size="lg"
                title="Upload document"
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
