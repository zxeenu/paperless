import { router, useForm } from "@inertiajs/react";
import { useEcho } from "@laravel/echo-react";
import {
    Badge,
    Box,
    Button,
    Drawer,
    Group,
    Modal,
    MultiSelect,
    Pagination,
    Paper,
    ScrollArea,
    Stack,
    Table,
    Text,
    Title,
    Tooltip,
} from "@mantine/core";
import { useMediaQuery } from "@mantine/hooks";
import {
    IconDownload,
    IconEdit,
    IconFileText,
    IconFolderPlus,
    IconInfoCircle,
    IconListDetails,
    IconPencilCheck,
    IconPlayerPlay,
    IconPlus,
    IconTrash,
    IconUpload,
} from "@tabler/icons-react";
import { type FormEvent, useEffect, useState } from "react";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import DocumentId from "@/components/DocumentId";
import DocumentProperties from "@/components/DocumentProperties";
import DocumentUpload, { DocumentDropTarget } from "@/components/DocumentUpload";
import ElectronicSignatureWorkflowBuilder, {
    type SignatureWorkflowDraft,
    type WorkflowBuilderValues,
} from "@/components/ElectronicSignatureWorkflowBuilder";
import WorkflowSummary from "@/components/WorkflowSummary";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { api } from "@/lib/api";
import { UPLOAD_HASH, UPLOAD_OPEN_DELAY_MS } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import { describeMissingBoxes, discardWorkflow, startWorkflow } from "@/lib/workflows";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["DocumentsPageProps"];
type Document = PageProps["documents"][number];
type FolderOption = PageProps["folders"][number];

const jsonHeaders = {
    Accept: "application/json",
    "X-Requested-With": "XMLHttpRequest",
};

/** Refreshes the list when an upload in the organization is being scanned, finishes or is refused, which may be one of the user's own. */
function DocumentUploadListener({ tenantId }: { tenantId: string }) {
    useEcho<{ document_id: string }>(
        `tenants.${tenantId}.documents`,
        [".DocumentScanning", ".DocumentUploaded", ".DocumentRefused"],
        () => {
            router.reload();
        },
    );

    return null;
}

function DocumentStatus({ document }: { document: Document }) {
    if (document.upload_ended) {
        return (
            <Badge color="green" variant="light" size="sm">
                Uploaded
            </Badge>
        );
    }
    if (document.scan_status === "pending" || document.scan_status === "failed") {
        return (
            <Tooltip
                label={
                    document.scan_status === "failed"
                        ? "The virus check couldn't run yet. It's tried again automatically."
                        : "Every upload is checked for viruses before anyone can use it."
                }
            >
                <Badge color="yellow" variant="light" size="sm">
                    Checking for viruses…
                </Badge>
            </Tooltip>
        );
    }

    return (
        <Badge color="yellow" variant="light" size="sm">
            Uploading
        </Badge>
    );
}

/** Why a new workflow can't be configured for the document, if it can't. */
function workflowBlockedReason(document: Document): string | false {
    const counts = document.workflow_counts;

    if (!document.upload_ended) return "Available once the upload has finished.";
    if (counts.approved > 0) return "This document has already been approved.";
    if (counts.pending > 0 || counts.recall_pending > 0) {
        return "A workflow is already in progress for this document.";
    }

    return false;
}

async function downloadDocument(document: Document) {
    const { data, error } = await api.GET("/documents/{document}/download-link", {
        params: { path: { document: document.id.toString() } },
    });

    if (error || !data) {
        throw new Error("The download link could not be generated.");
    }

    window.open(data.url, "_blank", "noopener,noreferrer");
}

/** Files the document in some of the user's folders. Taking it out is done from the folder. */
function AddToFolderForm({
    document,
    folders,
    onDone,
}: {
    document: Document;
    folders: FolderOption[];
    onDone: () => void;
}) {
    const form = useForm({ folder_ids: [] as string[] });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(`/documents/${document.id}/folders`, { preserveScroll: true, onSuccess: onDone });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <MultiSelect
                    label="Folders"
                    description="Everyone who can see a folder can see and download its documents. To take a document out, open the folder."
                    data={folders.map((folder) => {
                        const filed = document.folder_ids.includes(folder.id);

                        return {
                            value: folder.id,
                            label: filed ? `${folder.name} (already in it)` : folder.name,
                            disabled: filed,
                        };
                    })}
                    value={form.data.folder_ids}
                    onChange={(value) => form.setData("folder_ids", value)}
                    searchable
                    clearable
                    data-autofocus
                    error={form.errors.folder_ids}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button
                        type="submit"
                        loading={form.processing}
                        disabled={form.data.folder_ids.length === 0}
                    >
                        Add to folders
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function DocumentRow({
    document,
    actions,
}: {
    document: Document;
    actions: ActionSection<Document>[];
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
                        <DocumentId id={document.id} />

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
                <Group justify="flex-end">
                    <ActionMenu item={document} sections={actions} label="Document actions" />
                </Group>
            </Table.Td>
        </Table.Tr>
    );
}

function MobileDocumentRow({
    document,
    actions,
}: {
    document: Document;
    actions: ActionSection<Document>[];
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
                            <DocumentId id={document.id} />

                            <Text size="xs" c="dimmed" lineClamp={1}>
                                {document.content_type}
                            </Text>
                        </Box>
                    </Group>

                    <Group justify="flex-end">
                        <ActionMenu item={document} sections={actions} label="Document actions" />
                    </Group>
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
    const isMobile = useMediaQuery("(max-width: 48em)");
    const { tenant_id: tenantId } = useSharedPageProps();
    const [uploadOpened, setUploadOpened] = useState(false);
    // Files dropped on the page, listed in the drawer it opens.
    const [droppedFiles, setDroppedFiles] = useState<File[]>([]);

    // Read after mounting, since the server doesn't see the hash; cleared so a reload doesn't reopen
    // it. Opened after a pause, so the page has appeared before the drawer slides in over it.
    useEffect(() => {
        if (window.location.hash !== UPLOAD_HASH) return;
        window.history.replaceState(
            window.history.state,
            "",
            window.location.pathname + window.location.search,
        );
        const timer = window.setTimeout(() => setUploadOpened(true), UPLOAD_OPEN_DELAY_MS);

        return () => window.clearTimeout(timer);
    }, []);
    const [filing, setFiling] = useState<Document | null>(null);
    const [inspecting, setInspecting] = useState<Document | null>(null);
    const [builder, setBuilder] = useState<{
        document: Document;
        workflowId: string | null;
        initial?: WorkflowBuilderValues;
    } | null>(null);

    function closeUpload() {
        setUploadOpened(false);
        setDroppedFiles([]);
    }

    async function openBuilder(document: Document) {
        const workflowId = document.draft_workflow_id ?? null;

        if (!workflowId) {
            setBuilder({ document, workflowId: null });
            return;
        }

        const { data, error } = await api.GET("/workflows/{document_workflow}", {
            params: { path: { document_workflow: workflowId } },
            headers: jsonHeaders,
        });

        if (error || !data) {
            throw new Error(error?.message ?? "Could not load the workflow draft.");
        }

        setBuilder({
            document,
            workflowId,
            initial: {
                workflowName: data.name,
                levels: data.levels.map((level) => ({
                    id: level.id,
                    name: level.name,
                    signatories: level.signatories.map((signatory) => signatory.id),
                })),
                signatories: data.levels.flatMap((level) => level.signatories),
            },
        });
    }

    async function continueToPlacement(draft: SignatureWorkflowDraft) {
        const body = {
            name: draft.workflowName.trim(),
            levels: draft.levels.map((level) => ({
                name: level.name.trim(),
                user_ids: level.signatories,
            })),
        };

        const { data, error } = builder?.workflowId
            ? await api.PUT("/workflows/{document_workflow}", {
                  params: { path: { document_workflow: builder.workflowId } },
                  headers: jsonHeaders,
                  body,
              })
            : await api.POST("/documents/{document}/workflows", {
                  params: { path: { document: draft.document.id.toString() } },
                  headers: jsonHeaders,
                  body,
              });

        if (error || !data) {
            throw new Error(error?.message ?? "Could not save the workflow.");
        }

        setBuilder(null);
        router.visit(`/workflows/${data.id}/signature-placement`);
    }

    const documentActions: ActionSection<Document>[] = [
        {
            label: "Document",
            actions: [
                {
                    key: "download",
                    label: "Download",
                    icon: <IconDownload size={16} />,
                    disabled: (document) =>
                        !document.upload_ended && "Available once the upload has finished.",
                    run: downloadDocument,
                },
                {
                    key: "add-to-folder",
                    label: "Add to folder",
                    icon: <IconFolderPlus size={16} />,
                    disabled: (document) => {
                        if (!document.upload_ended)
                            return "Available once the upload has finished.";
                        if (props.folders.length === 0)
                            return "Create a folder first, on the Folders page.";
                        if (
                            props.folders.every((folder) => document.folder_ids.includes(folder.id))
                        ) {
                            return "It's in all of your folders.";
                        }
                        return false;
                    },
                    run: setFiling,
                },
                {
                    key: "properties",
                    label: "Properties",
                    icon: <IconInfoCircle size={16} />,
                    run: setInspecting,
                },
            ],
        },
        {
            label: "Signature workflow",
            actions: [
                {
                    key: "configure-workflow",
                    label: "Configure signature workflow",
                    icon: <IconEdit size={16} />,
                    hidden: (document) => Boolean(document.draft_workflow_id),
                    disabled: workflowBlockedReason,
                    run: openBuilder,
                },
                {
                    key: "edit-draft",
                    label: "Edit levels and signatories",
                    icon: <IconListDetails size={16} />,
                    hidden: (document) => !document.draft_workflow_id,
                    run: openBuilder,
                },
                {
                    key: "continue-placement",
                    label: "Continue signature placement",
                    icon: <IconPencilCheck size={16} />,
                    color: "blue",
                    hidden: (document) => !document.draft_workflow_id,
                    run: (document) =>
                        router.visit(
                            `/workflows/${document.draft_workflow_id}/signature-placement`,
                        ),
                },
                {
                    key: "start-workflow",
                    label: "Start workflow",
                    icon: <IconPlayerPlay size={16} />,
                    color: "teal",
                    hidden: (document) => !document.draft_workflow_id,
                    disabled: (document) =>
                        document.draft_signatories_without_boxes.length > 0 &&
                        describeMissingBoxes(document.draft_signatories_without_boxes),
                    run: async (document) => {
                        if (!document.draft_workflow_id) return;

                        const started = await startWorkflow({
                            id: document.draft_workflow_id,
                            subject: `The workflow for “${document.original_filename}”`,
                        });

                        if (started) router.reload();
                    },
                },
                {
                    key: "discard-draft",
                    label: "Discard draft",
                    icon: <IconTrash size={16} />,
                    color: "red",
                    hidden: (document) =>
                        !document.draft_workflow_id || !document.can_discard_draft,
                    run: (document) => {
                        if (!document.draft_workflow_id) return;

                        discardWorkflow({
                            id: document.draft_workflow_id,
                            subject: `The draft workflow for “${document.original_filename}”`,
                        });
                    },
                },
            ],
        },
    ];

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

                {tenantId && <DocumentUploadListener key={tenantId} tenantId={tenantId} />}

                <DocumentDropTarget
                    disabled={uploadOpened}
                    onFiles={(files) => {
                        setDroppedFiles(files);
                        setUploadOpened(true);
                    }}
                />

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
                                                actions={documentActions}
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
                                        actions={documentActions}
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
                opened={builder !== null}
                onClose={() => setBuilder(null)}
                closeOnEscape
                position="right"
                size={isMobile ? "100%" : "xl"}
                title={
                    <Title order={4}>
                        {builder?.workflowId
                            ? "Edit electronic signature workflow"
                            : "Configure electronic signature workflow"}
                    </Title>
                }
            >
                {builder && (
                    <ElectronicSignatureWorkflowBuilder
                        key={builder.workflowId ?? builder.document.id}
                        document={builder.document}
                        initial={builder.initial}
                        onContinue={continueToPlacement}
                    />
                )}
            </Drawer>

            <Modal
                opened={filing !== null}
                onClose={() => setFiling(null)}
                title="Add to folder"
                size="lg"
            >
                {filing && (
                    <AddToFolderForm
                        key={filing.id}
                        document={filing}
                        folders={props.folders}
                        onDone={() => setFiling(null)}
                    />
                )}
            </Modal>

            <Drawer
                opened={inspecting !== null}
                onClose={() => setInspecting(null)}
                position="right"
                size="md"
                title={<Title order={4}>Properties</Title>}
            >
                {inspecting && (
                    <DocumentProperties key={inspecting.id} documentId={inspecting.id} />
                )}
            </Drawer>

            <Drawer
                opened={uploadOpened}
                closeOnEscape
                onClose={closeUpload}
                position="right"
                size="lg"
                // Slower than the default, so closing after an upload doesn't feel abrupt.
                transitionProps={{ duration: 450, timingFunction: "ease" }}
                title={<Title order={4}>Upload documents</Title>}
            >
                <Stack gap="lg">
                    <Text size="sm" c="dimmed">
                        Add up to five PDFs by dropping them on the box or choosing them, check the
                        list, then upload.
                    </Text>

                    <DocumentUpload
                        maxBytes={props.max_upload_bytes}
                        initialFiles={droppedFiles}
                        onUploaded={() => router.reload()}
                        onFinished={closeUpload}
                    />
                </Stack>
            </Drawer>
        </>
    );
}
