import { Link, router } from "@inertiajs/react";
import { useEchoPresence } from "@laravel/echo-react";
import {
    Alert,
    Anchor,
    Avatar,
    Badge,
    Box,
    Button,
    Center,
    FileButton,
    Grid,
    Group,
    Image,
    Loader,
    Pagination,
    Paper,
    Stack,
    Tabs,
    Text,
    Title,
    Tooltip,
} from "@mantine/core";
import {
    IconCircleCheck,
    IconCircleX,
    IconClockHour4,
    IconDownload,
    IconEye,
    IconInbox,
    IconListCheck,
    IconPencil,
    IconSignature,
    IconUpload,
} from "@tabler/icons-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection, rowProps } from "@/components/ActionMenu";
import DocumentId from "@/components/DocumentId";
import FileDropZone from "@/components/FileDropZone";
import PageHeader from "@/components/PageHeader";
import SignaturePad from "@/components/SignaturePad";
import { WorkflowStatusBadge, WorkflowTypeBadge } from "@/components/WorkflowBadges";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import i18n from "@/i18n";
import { api } from "@/lib/api";
import { downloadDocument } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import { checkImageSize, imageSizeLimit } from "@/lib/images";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["SignaturesPageProps"];
type SignatureRequest = PageProps["requests"][number];
type Tab = PageProps["tab"];

const TABS: { value: Tab; label: string; empty: string }[] = [
    {
        value: "waiting",
        label: i18n.t("signatures:index.waitingForMe"),
        empty: i18n.t("signatures:index.nothingIsWaitingFor"),
    },
    {
        value: "upcoming",
        label: i18n.t("signatures:index.upcoming"),
        empty: i18n.t("signatures:index.youArenTIn"),
    },
    {
        value: "completed",
        label: i18n.t("signatures:index.completed"),
        empty: i18n.t("signatures:index.documentsYouApproveOr"),
    },
];

function initials(name: string) {
    return name
        .split(/\s+/)
        .map((part) => part[0])
        .slice(0, 2)
        .join("")
        .toUpperCase();
}

function describeBoxes({ box_count: count, pages }: SignatureRequest) {
    if (count === 0) return i18n.t("signatures:index.noSignatureBoxes");

    return i18n.t(
        pages.length === 1 ? "signatures:index.boxesOnPage" : "signatures:index.boxesOnPages",
        {
            count,
            pages: pages.join(", "),
        },
    );
}

function RequestState({ request, tab }: { request: SignatureRequest; tab: Tab }) {
    const { t } = useTranslation("signatures");

    if (tab === "waiting") {
        return (
            <Button
                component={Link}
                href={url.GET("/workflows/{document_workflow}/review", {
                    params: { path: { document_workflow: request.workflow.id } },
                })}
                size="xs"
                variant="light"
            >
                {t("index.reviewAndSign")}
            </Button>
        );
    }

    if (tab === "upcoming") {
        return (
            <Badge variant="light" color="gray" leftSection={<IconClockHour4 size={12} />}>
                {t("index.afterLevel", { level: request.level - 1 })}
            </Badge>
        );
    }

    const approved = request.status === "approved";

    return (
        <Badge
            variant="light"
            color={approved ? "teal" : "red"}
            leftSection={approved ? <IconCircleCheck size={12} /> : <IconCircleX size={12} />}
        >
            {approved ? t("index.approved") : t("index.rejected")}
        </Badge>
    );
}

/** Where the whole workflow stands, not just the user's part in it. */
function WorkflowState({ workflow }: { workflow: SignatureRequest["workflow"] }) {
    const { t } = useTranslation("signatures");

    const level =
        workflow.current_level !== null && workflow.current_level !== undefined
            ? { level: workflow.current_level, levelCount: workflow.level_count }
            : null;

    const detail: Partial<Record<SignatureRequest["workflow"]["status"], string>> = {
        pending: level ? t("index.at", level) : t("index.inProgress"),
        recall_pending: t("index.pausedWhileARecall"),
        rejected: level ? t("index.stoppedAt", level) : t("index.stopped"),
    };

    return (
        <Group gap={6} wrap="nowrap">
            <WorkflowStatusBadge status={workflow.status} />
            {detail[workflow.status] && (
                <Text size="xs" c="dimmed" lineClamp={1}>
                    {detail[workflow.status]}
                </Text>
            )}
        </Group>
    );
}

const requestActions: ActionSection<SignatureRequest>[] = [
    {
        label: i18n.t("signatures:index.document"),
        actions: [
            {
                key: "view",
                label: i18n.t("signatures:index.viewDocument"),
                icon: <IconEye size={16} />,
                row: true,
                href: (request) =>
                    url.GET("/workflows/{document_workflow}/review", {
                        params: { path: { document_workflow: request.workflow.id } },
                    }),
            },
            {
                key: "download",
                label: i18n.t("signatures:index.downloadPdf"),
                icon: <IconDownload size={16} />,
                run: (request) => downloadDocument(request.document.id),
            },
        ],
    },
    {
        label: i18n.t("signatures:index.workflow"),
        actions: [
            {
                key: "approvals",
                label: i18n.t("signatures:index.viewApprovals"),
                icon: <IconListCheck size={16} />,
                href: (request) =>
                    url.GET("/workflows/{document_workflow}/approvals", {
                        params: { path: { document_workflow: request.workflow.id } },
                    }),
            },
        ],
    },
];

function RequestRow({ request, tab }: { request: SignatureRequest; tab: Tab }) {
    const { t } = useTranslation("signatures");

    const when =
        tab === "completed"
            ? t("index.decided", { decidedAt: formatDate(request.decided_at) })
            : tab === "waiting"
              ? t("index.requested", { requestedAt: formatDate(request.requested_at) })
              : t("index.levelOf", {
                    level: request.level,
                    levelCount: request.workflow.level_count,
                });

    return (
        <Paper withBorder radius="sm" p="sm" {...rowProps(requestActions, request)}>
            {/* The actions drop below the details when the card is too narrow for both. */}
            <Group justify="space-between" align="flex-start" gap="sm">
                <Group
                    gap="sm"
                    align="flex-start"
                    wrap="nowrap"
                    style={{ flex: "1 1 260px", minWidth: 0 }}
                >
                    <Tooltip label={t("index.requestedBy", { name: request.requested_by.name })}>
                        <Avatar size="md" radius="xl">
                            {initials(request.requested_by.name)}
                        </Avatar>
                    </Tooltip>

                    <Stack gap={4} style={{ minWidth: 0 }}>
                        <Box>
                            <Anchor
                                component={Link}
                                href={url.GET("/workflows/{document_workflow}/review", {
                                    params: { path: { document_workflow: request.workflow.id } },
                                })}
                                size="sm"
                                fw={500}
                                lineClamp={1}
                                c="inherit"
                            >
                                {request.document.original_filename}
                            </Anchor>
                            <DocumentId id={request.document.id} />
                            <Text size="xs" c="dimmed" lineClamp={1}>
                                {t("index.from", {
                                    workflow: request.workflow.name,
                                    level: request.level_name,
                                    requester: request.requested_by.name,
                                })}
                            </Text>
                        </Box>

                        <WorkflowState workflow={request.workflow} />

                        <Group gap="xs">
                            <WorkflowTypeBadge type={request.workflow.type} />
                            <Text size="xs" c="dimmed">
                                {describeBoxes(request)} · {when}
                            </Text>
                        </Group>

                        {request.rejection_reason && (
                            <Text size="xs" c="red" lineClamp={2}>
                                “{request.rejection_reason}”
                            </Text>
                        )}
                    </Stack>
                </Group>

                <Group
                    gap={4}
                    justify="flex-end"
                    style={{ minWidth: 0, marginInlineStart: "auto" }}
                >
                    <RequestState request={request} tab={tab} />
                    <ActionMenu
                        item={request}
                        sections={requestActions}
                        label={t("index.documentActions")}
                    />
                </Group>
            </Group>
        </Paper>
    );
}

const MAX_SIGNATURE_BYTES = 1024 * 1024;

/** How long to wait for the server's verdict before letting the user try again. */
const PROCESSING_TIMEOUT_MS = 30_000;

async function uploadSignature(file: File) {
    // Checked here for a quick answer; the server checks the file's contents either way.
    if (file.type !== "image/png") {
        throw new Error(i18n.t("signatures:index.yourSignatureMustBe"));
    }
    if (file.size > MAX_SIGNATURE_BYTES) {
        throw new Error(i18n.t("signatures:index.yourSignatureMustBe2"));
    }
    await checkImageSize(file, i18n.t("signatures:index.yourSignature"));

    // Storage takes exactly this many bytes: the upload link is signed for the size.
    const { data: upload, error } = await api.POST("/signatures/upload/start", {
        headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
        body: { size_bytes: file.size },
    });

    if (error || !upload) {
        const message = (error as { message?: unknown } | undefined)?.message;
        throw new Error(
            typeof message === "string" ? message : i18n.t("signatures:index.yourSignatureCouldnT"),
        );
    }

    const response = await fetch(upload.url, {
        method: upload.method,
        headers: upload.headers,
        body: file,
    });

    if (!response.ok) {
        throw new Error(
            i18n.t("signatures:index.storageUploadFailed", { status: response.status }),
        );
    }
}

type UploadState = "idle" | "uploading" | "processing";

/** Hears when the server has checked an uploaded signature. */
function SignatureProcessedListener({
    userId,
    onProcessed,
}: {
    userId: string;
    onProcessed: (saved: boolean, reason: string | null) => void;
}) {
    useEchoPresence<{ saved: boolean; reason: string | null }>(
        `users.${userId}`,
        ".SignatureProcessed",
        (event) => onProcessed(event.saved, event.reason),
    );

    return null;
}

function SavedSignatureCard({ saved }: { saved: PageProps["saved_signature"] }) {
    const { t } = useTranslation("signatures");

    const { user_id: userId } = useSharedPageProps();
    const [state, setState] = useState<UploadState>("idle");
    const [error, setError] = useState<string | null>(null);
    const [notice, setNotice] = useState<string | null>(null);
    const hasSignature = Boolean(saved);
    const [drawing, setDrawing] = useState(false);

    useEffect(() => {
        if (state !== "processing") return;

        const timer = window.setTimeout(() => {
            // Still listening: the answer updates the signature whenever it comes.
            setState("idle");
            setNotice(
                t(hasSignature ? "index.stillCheckingKeepsCurrent" : "index.yourSignatureIsStill"),
            );
        }, PROCESSING_TIMEOUT_MS);

        return () => window.clearTimeout(timer);
    }, [state, hasSignature, t]);

    async function choose(file: File | null) {
        if (!file) return;

        setState("uploading");
        setError(null);
        setNotice(null);

        try {
            await uploadSignature(file);
            setState("processing");
        } catch (caught) {
            setState("idle");
            setError(caught instanceof Error ? caught.message : t("index.yourSignatureCouldnT2"));
        }
    }

    function processed(savedNow: boolean, reason: string | null) {
        setState("idle");
        setNotice(null);

        // A rejection arrives as an error notification too; the alert keeps it in view.
        if (savedNow) {
            router.reload({ only: ["saved_signature"] });
        } else {
            setError(reason ?? t("index.yourSignatureWasnT"));
        }
    }

    return (
        <Paper withBorder radius="sm" p="md">
            {userId && <SignatureProcessedListener userId={userId} onProcessed={processed} />}

            <Stack gap="md">
                <Box>
                    <Title order={4}>{t("index.mySignature")}</Title>
                    <Text size="xs" c="dimmed">
                        {t("index.usedToFillYour")}
                    </Text>
                </Box>

                <FileDropZone
                    h={120}
                    disabled={state !== "idle"}
                    onFiles={([file]) => void choose(file)}
                    onRefuse={setError}
                    style={{
                        // Signatures are usually dark ink on a transparent background.
                        background: saved ? "white" : undefined,
                    }}
                >
                    {(dragging) => (
                        <Center h="100%" p="xs">
                            {dragging ? (
                                <Stack align="center" gap={4}>
                                    <IconUpload size={28} stroke={1.5} />
                                    <Text size="xs" c="dimmed">
                                        {t("index.dropYourPngTo")}
                                    </Text>
                                </Stack>
                            ) : state === "processing" ? (
                                <Stack align="center" gap={4}>
                                    <Loader size="sm" />
                                    <Text size="xs" c="dimmed">
                                        {t("index.checkingYourSignature")}
                                    </Text>
                                </Stack>
                            ) : saved ? (
                                <Image
                                    src={saved.url}
                                    alt={t("index.yourSavedSignature")}
                                    h="100%"
                                    fit="contain"
                                />
                            ) : (
                                <Stack align="center" gap={4}>
                                    <IconSignature size={28} stroke={1.5} color="gray" />
                                    <Text size="xs" c="dimmed">
                                        {t("index.noSignatureSaved")}
                                    </Text>
                                </Stack>
                            )}
                        </Center>
                    )}
                </FileDropZone>

                {saved && (
                    <Text size="xs" c="dimmed">
                        {t("index.saved", { uploadedAt: formatDate(saved.uploaded_at) })}
                    </Text>
                )}

                {error && (
                    <Alert color="red" variant="light" p="xs">
                        <Text size="xs">{error}</Text>
                    </Alert>
                )}
                {notice && (
                    <Alert color="blue" variant="light" p="xs">
                        <Text size="xs">{notice}</Text>
                    </Alert>
                )}

                <SignaturePad opened={drawing} onClose={() => setDrawing(false)} onSave={choose} />

                <Group grow>
                    <Button
                        variant="default"
                        size="xs"
                        leftSection={<IconPencil size={14} />}
                        disabled={state !== "idle"}
                        onClick={() => setDrawing(true)}
                    >
                        {t("index.draw")}
                    </Button>
                    <FileButton onChange={choose} accept="image/png">
                        {(props) => (
                            <Button
                                {...props}
                                variant={saved ? "default" : "filled"}
                                size="xs"
                                leftSection={<IconUpload size={14} />}
                                loading={state !== "idle"}
                            >
                                {saved ? t("index.replace") : t("index.uploadPng")}
                            </Button>
                        )}
                    </FileButton>
                </Group>

                <Text size="xs" c="dimmed">
                    {t("index.drawYourSignatureOr", { dimensions: imageSizeLimit() })}
                </Text>
            </Stack>
        </Paper>
    );
}

export default function SignaturesIndex(props: PageProps) {
    const { t } = useTranslation("signatures");

    const { tab, counts } = props;

    function visit(next: { tab?: Tab; page?: number }) {
        const nextTab = next.tab ?? tab;

        router.get(
            url.GET("/signatures"),
            {
                ...(nextTab !== "waiting" ? { tab: nextTab } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    const empty = TABS.find((item) => item.value === tab)?.empty;

    return (
        <Stack gap="lg">
            <PageHeader title={t("index.title")} description={t("index.documentsWaitingForYour")} />

            <Grid gap="lg">
                <Grid.Col span={{ base: 12, md: 8 }}>
                    <Stack gap="md">
                        <Tabs
                            value={tab}
                            onChange={(value) => value && visit({ tab: value as Tab })}
                        >
                            <Tabs.List>
                                {TABS.map(({ value, label }) => (
                                    <Tabs.Tab
                                        key={value}
                                        value={value}
                                        rightSection={
                                            counts[value] > 0 ? (
                                                <Badge
                                                    size="xs"
                                                    circle
                                                    variant={
                                                        value === "waiting" ? "filled" : "light"
                                                    }
                                                    color={value === "waiting" ? undefined : "gray"}
                                                >
                                                    {counts[value]}
                                                </Badge>
                                            ) : undefined
                                        }
                                    >
                                        {label}
                                    </Tabs.Tab>
                                ))}
                            </Tabs.List>
                        </Tabs>

                        {props.requests.length === 0 ? (
                            <Paper withBorder radius="sm">
                                <Stack align="center" py="xl" px="md" gap="xs">
                                    <IconInbox size={32} stroke={1.5} color="gray" />
                                    <Text size="sm" c="dimmed" ta="center">
                                        {empty}
                                    </Text>
                                </Stack>
                            </Paper>
                        ) : (
                            <Stack gap="xs">
                                {props.requests.map((request) => (
                                    <RequestRow
                                        key={request.participant_id}
                                        request={request}
                                        tab={tab}
                                    />
                                ))}
                            </Stack>
                        )}

                        {props.last_page > 1 && (
                            <Group justify="flex-end">
                                <Pagination
                                    size="sm"
                                    value={props.current_page}
                                    total={props.last_page}
                                    onChange={(page) => visit({ page })}
                                />
                            </Group>
                        )}
                    </Stack>
                </Grid.Col>

                <Grid.Col span={{ base: 12, md: 4 }}>
                    <SavedSignatureCard saved={props.saved_signature} />
                </Grid.Col>
            </Grid>
        </Stack>
    );
}
