import { Link, router, useForm } from "@inertiajs/react";
import { useEchoPresence } from "@laravel/echo-react";
import {
    Anchor,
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
    IconChecklist,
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
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection, rowHref, rowProps } from "@/components/ActionMenu";
import DocumentId from "@/components/DocumentId";
import DocumentProperties from "@/components/DocumentProperties";
import DocumentUpload, {
    DocumentDropTarget,
    MAX_FILES_PER_DROP,
} from "@/components/DocumentUpload";
import ElectronicSignatureWorkflowBuilder, {
    type SignatureWorkflowDraft,
    type WorkflowBuilderValues,
} from "@/components/ElectronicSignatureWorkflowBuilder";
import WorkflowSummary from "@/components/WorkflowSummary";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import i18n from "@/i18n";
import { api } from "@/lib/api";
import { downloadDocument, UPLOAD_HASH, UPLOAD_OPEN_DELAY_MS } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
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
    useEchoPresence<{ document_id: string }>(
        `tenants.${tenantId}.documents`,
        [".DocumentScanning", ".DocumentUploaded", ".DocumentRefused"],
        () => {
            router.reload();
        },
    );

    return null;
}

function DocumentStatus({ document }: { document: Document }) {
    const { t } = useTranslation("documents");

    if (document.upload_ended) {
        return (
            <Badge color="green" variant="light" size="sm">
                {t("status.uploaded")}
            </Badge>
        );
    }
    if (document.scan_status === "pending" || document.scan_status === "failed") {
        return (
            <Tooltip
                label={
                    document.scan_status === "failed"
                        ? t("status.checkFailedHint")
                        : t("status.checkingHint")
                }
            >
                <Badge color="yellow" variant="light" size="sm">
                    {t("status.checking")}
                </Badge>
            </Tooltip>
        );
    }

    return (
        <Badge color="yellow" variant="light" size="sm">
            {t("status.uploading")}
        </Badge>
    );
}

/** Why a new workflow can't be configured for the document, if it can't. */
function workflowBlockedReason(document: Document): string | false {
    const counts = document.workflow_counts;

    if (!document.upload_ended) return i18n.t("documents:blocked.uploading");
    if (counts.approved > 0) return i18n.t("documents:blocked.approved");
    if (counts.pending > 0 || counts.recall_pending > 0) {
        return i18n.t("documents:blocked.inProgress");
    }

    return false;
}

/** Files the document in some of the folders the user may add to. Taking it out is done from the folder. */
function AddToFolderForm({
    document,
    folders,
    onDone,
}: {
    document: Document;
    folders: FolderOption[];
    onDone: () => void;
}) {
    const { t } = useTranslation("documents");
    const form = useForm({ folder_ids: [] as string[] });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(
            url.POST("/documents/{document}/folders", {
                params: { path: { document: document.id } },
            }),
            { preserveScroll: true, onSuccess: onDone },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <MultiSelect
                    label={t("addToFolder.label")}
                    description={t("addToFolder.description")}
                    data={folders.map((folder) => {
                        const filed = document.folder_ids.includes(folder.id);

                        return {
                            value: folder.id,
                            label: filed
                                ? t("addToFolder.alreadyIn", { name: folder.name })
                                : folder.name,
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
                        {t("cancel", { ns: "common" })}
                    </Button>
                    <Button
                        type="submit"
                        loading={form.processing}
                        disabled={form.data.folder_ids.length === 0}
                    >
                        {t("addToFolder.submit")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

/** The file's name, a link to what its row opens when that's a page, so it's reachable by keyboard. */
function DocumentName({
    document,
    actions,
    lineClamp,
}: {
    document: Document;
    actions: ActionSection<Document>[];
    lineClamp: number;
}) {
    const href = rowHref(actions, document);

    if (!href) {
        return (
            <Text size="sm" fw={500} lineClamp={lineClamp}>
                {document.original_filename}
            </Text>
        );
    }

    return (
        <Anchor component={Link} href={href} size="sm" fw={500} lineClamp={lineClamp} c="inherit">
            {document.original_filename}
        </Anchor>
    );
}

function DocumentRow({
    document,
    actions,
}: {
    document: Document;
    actions: ActionSection<Document>[];
}) {
    const { t } = useTranslation("documents");

    return (
        <Table.Tr {...rowProps(actions, document)}>
            <Table.Td>
                <Group gap="sm" wrap="nowrap">
                    <IconFileText size={20} stroke={1.5} color="gray" style={{ flexShrink: 0 }} />

                    <Stack gap={2}>
                        <DocumentName document={document} actions={actions} lineClamp={1} />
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
                    <ActionMenu item={document} sections={actions} label={t("actions.label")} />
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
    const { t } = useTranslation("documents");

    return (
        <Paper withBorder radius="sm" p="sm" {...rowProps(actions, document)}>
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
                            <DocumentName document={document} actions={actions} lineClamp={2} />
                            <DocumentId id={document.id} />

                            <Text size="xs" c="dimmed" lineClamp={1}>
                                {document.content_type}
                            </Text>
                        </Box>
                    </Group>
                </Group>

                <Group justify="space-between" align="center">
                    <DocumentStatus document={document} />

                    <Text size="xs" c="dimmed">
                        {formatDate(document.upload_started)}
                    </Text>
                </Group>

                <ActionMenu item={document} sections={actions} label={t("actions.label")} />

                <Box>
                    <Text size="xs" c="dimmed" mb={5}>
                        {t("columns.workflows")}
                    </Text>

                    <WorkflowSummary counts={document.workflow_counts} />
                </Box>
            </Stack>
        </Paper>
    );
}

export default function Documents(props: PageProps) {
    const { t } = useTranslation("documents");
    const isMobile = useMediaQuery("(max-width: 48em)");
    const { tenant_id: tenantId } = useSharedPageProps();
    const [uploadOpened, setUploadOpened] = useState(props.opens_upload);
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
        // Opened from a link (`?upload=true`): drop the flag, so reloading the page doesn't reopen it.
        if (props.opens_upload) {
            router.replace({
                url: url.GET("/documents", { params: { query: { page: props.current_page } } }),
                props: (current) => ({ ...current, opens_upload: false }),
                preserveScroll: true,
                preserveState: true,
            });
        }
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
            throw new Error(error?.message ?? t("builder.loadFailed"));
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
                    slaDays: level.sla_days ?? null,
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
                sla_days: level.slaDays ?? null,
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
            throw new Error(error?.message ?? t("builder.saveFailed"));
        }

        setBuilder(null);
        router.visit(
            url.GET("/workflows/{document_workflow}/signature-placement", {
                params: { path: { document_workflow: data.id } },
            }),
        );
    }

    const documentActions: ActionSection<Document>[] = [
        {
            label: t("actions.document"),
            actions: [
                {
                    key: "download",
                    label: t("actions.download"),
                    icon: <IconDownload size={16} />,
                    disabled: (document) => !document.upload_ended && t("blocked.uploading"),
                    run: (document) => downloadDocument(document.id.toString()),
                },
                {
                    key: "add-to-folder",
                    label: t("actions.addToFolder"),
                    icon: <IconFolderPlus size={16} />,
                    disabled: (document) => {
                        if (!document.upload_ended) return t("blocked.uploading");
                        if (props.folders.length === 0) return t("blocked.noFolders");
                        if (
                            props.folders.every((folder) => document.folder_ids.includes(folder.id))
                        ) {
                            return t("blocked.inEveryFolder");
                        }
                        return false;
                    },
                    run: setFiling,
                },
                {
                    key: "properties",
                    label: t("actions.properties"),
                    icon: <IconInfoCircle size={16} />,
                    run: setInspecting,
                },
            ],
        },
        {
            label: t("actions.signatureWorkflow"),
            actions: [
                {
                    key: "view-approvals",
                    primary: true,
                    label: t("actions.viewApprovals"),
                    icon: <IconChecklist size={16} />,
                    color: "blue",
                    hidden: (document) => !document.current_workflow_id,
                    row: true,
                    // Shown only when the document has one.
                    href: (document) =>
                        url.GET("/workflows/{document_workflow}/approvals", {
                            params: {
                                path: { document_workflow: document.current_workflow_id ?? "" },
                            },
                        }),
                },
                {
                    key: "configure-workflow",
                    row: true,
                    primary: true,
                    label: t("actions.configureWorkflow"),
                    icon: <IconEdit size={16} />,
                    hidden: (document) => Boolean(document.draft_workflow_id),
                    disabled: workflowBlockedReason,
                    run: openBuilder,
                },
                {
                    key: "edit-draft",
                    label: t("actions.editDraft"),
                    icon: <IconListDetails size={16} />,
                    hidden: (document) => !document.draft_workflow_id,
                    run: openBuilder,
                },
                {
                    key: "continue-placement",
                    label: t("actions.continuePlacement"),
                    icon: <IconPencilCheck size={16} />,
                    color: "blue",
                    hidden: (document) => !document.draft_workflow_id,
                    row: true,
                    // Shown only when the document has one.
                    href: (document) =>
                        url.GET("/workflows/{document_workflow}/signature-placement", {
                            params: {
                                path: { document_workflow: document.draft_workflow_id ?? "" },
                            },
                        }),
                },
                {
                    key: "start-workflow",
                    primary: true,
                    label: t("actions.startWorkflow"),
                    icon: <IconPlayerPlay size={16} />,
                    color: "teal",
                    hidden: (document) => !document.draft_workflow_id,
                    disabled: (document) =>
                        document.draft_signatories_without_boxes.length > 0 &&
                        describeMissingBoxes(document.draft_signatories_without_boxes),
                    run: async (document) => {
                        if (!document.draft_workflow_id) return;

                        await startWorkflow({
                            id: document.draft_workflow_id,
                            subject: t("actions.workflowSubject", {
                                name: document.original_filename,
                            }),
                        });
                    },
                },
                {
                    key: "discard-draft",
                    label: t("actions.discardDraft"),
                    icon: <IconTrash size={16} />,
                    color: "red",
                    hidden: (document) =>
                        !document.draft_workflow_id || !document.can_discard_draft,
                    run: (document) => {
                        if (!document.draft_workflow_id) return;

                        discardWorkflow({
                            id: document.draft_workflow_id,
                            subject: t("actions.draftSubject", {
                                name: document.original_filename,
                            }),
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
                        <Title order={2}>{t("title")}</Title>

                        <Text size="sm" c="dimmed">
                            {t("description")}
                        </Text>
                    </Stack>

                    <Button
                        size="sm"
                        variant="default"
                        radius="sm"
                        leftSection={<IconUpload size={16} stroke={1.5} />}
                        onClick={() => setUploadOpened(true)}
                    >
                        {t("upload")}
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
                                {t("empty.title")}
                            </Text>

                            <Text size="xs" c="dimmed" ta="center">
                                {t("empty.description")}
                            </Text>

                            <Button
                                size="sm"
                                variant="light"
                                color="gray"
                                leftSection={<IconPlus size={14} />}
                                mt="xs"
                                onClick={() => setUploadOpened(true)}
                            >
                                {t("empty.upload")}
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
                                            <Table.Th>{t("columns.document")}</Table.Th>
                                            <Table.Th>{t("columns.status")}</Table.Th>
                                            <Table.Th>{t("columns.workflows")}</Table.Th>
                                            <Table.Th>{t("columns.uploaded")}</Table.Th>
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
                        {t("count", { count: props.total })}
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
                        {builder?.workflowId ? t("builder.edit") : t("builder.configure")}
                    </Title>
                }
            >
                {builder && (
                    <ElectronicSignatureWorkflowBuilder
                        key={builder.workflowId ?? builder.document.id}
                        document={builder.document}
                        initial={builder.initial}
                        maxSlaDays={props.max_sla_days}
                        onContinue={continueToPlacement}
                    />
                )}
            </Drawer>

            <Modal
                opened={filing !== null}
                onClose={() => setFiling(null)}
                title={t("actions.addToFolder")}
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
                title={<Title order={4}>{t("properties.title")}</Title>}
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
                title={<Title order={4}>{t("uploadDrawer.title")}</Title>}
            >
                <Stack gap="lg">
                    <Text size="sm" c="dimmed">
                        {t("uploadDrawer.intro", { count: MAX_FILES_PER_DROP })}
                    </Text>

                    <DocumentUpload
                        maxBytes={props.max_upload_bytes}
                        initialFiles={droppedFiles}
                        folders={props.folders}
                        onUploaded={() => router.reload()}
                        onFinished={closeUpload}
                    />
                </Stack>
            </Drawer>
        </>
    );
}
