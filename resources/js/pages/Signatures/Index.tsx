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
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import DocumentId from "@/components/DocumentId";
import FileDropZone from "@/components/FileDropZone";
import PageHeader from "@/components/PageHeader";
import SignaturePad from "@/components/SignaturePad";
import { WorkflowStatusBadge, WorkflowTypeBadge } from "@/components/WorkflowBadges";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { api } from "@/lib/api";
import { downloadDocument } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import { checkImageSize, IMAGE_SIZE_LIMIT } from "@/lib/images";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["SignaturesPageProps"];
type SignatureRequest = PageProps["requests"][number];
type Tab = PageProps["tab"];

const TABS: { value: Tab; label: string; empty: string }[] = [
    {
        value: "waiting",
        label: "Waiting for me",
        empty: "Nothing is waiting for your signature.",
    },
    {
        value: "upcoming",
        label: "Upcoming",
        empty: "You aren't in any later approval levels.",
    },
    {
        value: "completed",
        label: "Completed",
        empty: "Documents you approve or reject will appear here.",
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
    if (count === 0) return "No signature boxes";

    const boxes = `${count} ${count === 1 ? "box" : "boxes"}`;

    return `${boxes} on page${pages.length === 1 ? "" : "s"} ${pages.join(", ")}`;
}

function RequestState({ request, tab }: { request: SignatureRequest; tab: Tab }) {
    if (tab === "waiting") {
        return (
            <Button
                component={Link}
                href={`/workflows/${request.workflow.id}/review`}
                size="xs"
                variant="light"
            >
                Review and sign
            </Button>
        );
    }

    if (tab === "upcoming") {
        return (
            <Badge variant="light" color="gray" leftSection={<IconClockHour4 size={12} />}>
                After level {request.level - 1}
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
            {approved ? "Approved" : "Rejected"}
        </Badge>
    );
}

/** Where the whole workflow stands, not just the user's part in it. */
function WorkflowState({ workflow }: { workflow: SignatureRequest["workflow"] }) {
    const level =
        workflow.current_level !== null && workflow.current_level !== undefined
            ? `level ${workflow.current_level} of ${workflow.level_count}`
            : null;

    const detail: Partial<Record<SignatureRequest["workflow"]["status"], string>> = {
        pending: level ? `At ${level}` : "In progress",
        recall_pending: "Paused while a recall is reviewed",
        rejected: level ? `Stopped at ${level}` : "Stopped",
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
        label: "Document",
        actions: [
            {
                key: "view",
                label: "View document",
                icon: <IconEye size={16} />,
                run: (request) => router.visit(`/workflows/${request.workflow.id}/review`),
            },
            {
                key: "download",
                label: "Download PDF",
                icon: <IconDownload size={16} />,
                run: (request) => downloadDocument(request.document.id),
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
                run: (request) => router.visit(`/workflows/${request.workflow.id}/approvals`),
            },
        ],
    },
];

function RequestRow({ request, tab }: { request: SignatureRequest; tab: Tab }) {
    const when =
        tab === "completed"
            ? `Decided ${formatDate(request.decided_at)}`
            : tab === "waiting"
              ? `Requested ${formatDate(request.requested_at)}`
              : `Level ${request.level} of ${request.workflow.level_count}`;

    return (
        <Paper withBorder radius="sm" p="sm">
            <Group justify="space-between" align="flex-start" wrap="nowrap" gap="sm">
                <Group gap="sm" align="flex-start" wrap="nowrap" style={{ minWidth: 0 }}>
                    <Tooltip label={`Requested by ${request.requested_by.name}`}>
                        <Avatar size="md" radius="xl">
                            {initials(request.requested_by.name)}
                        </Avatar>
                    </Tooltip>

                    <Stack gap={4} style={{ minWidth: 0 }}>
                        <Box>
                            <Anchor
                                component={Link}
                                href={`/workflows/${request.workflow.id}/review`}
                                size="sm"
                                fw={500}
                                lineClamp={1}
                                c="inherit"
                            >
                                {request.document.original_filename}
                            </Anchor>
                            <DocumentId id={request.document.id} />
                            <Text size="xs" c="dimmed" lineClamp={1}>
                                {request.workflow.name} · {request.level_name} · from{" "}
                                {request.requested_by.name}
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

                <Group gap={4} wrap="nowrap" style={{ flexShrink: 0 }}>
                    <RequestState request={request} tab={tab} />
                    <ActionMenu item={request} sections={requestActions} label="Document actions" />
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
        throw new Error("Your signature must be a PNG image.");
    }
    if (file.size > MAX_SIGNATURE_BYTES) {
        throw new Error("Your signature must be 1 MB or smaller.");
    }
    await checkImageSize(file, "Your signature");

    // Storage takes exactly this many bytes: the upload link is signed for the size.
    const { data: upload, error } = await api.POST("/signatures/upload/start", {
        headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
        body: { size_bytes: file.size },
    });

    if (error || !upload) {
        const message = (error as { message?: unknown } | undefined)?.message;
        throw new Error(
            typeof message === "string" ? message : "Your signature couldn't be uploaded.",
        );
    }

    const response = await fetch(upload.url, {
        method: upload.method,
        headers: upload.headers,
        body: file,
    });

    if (!response.ok) {
        throw new Error(`Storage upload failed (${response.status}).`);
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
                `Your signature is still being checked for viruses. It appears here once it's done${
                    hasSignature ? "; until then your current one is used" : ""
                }.`,
            );
        }, PROCESSING_TIMEOUT_MS);

        return () => window.clearTimeout(timer);
    }, [state, hasSignature]);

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
            setError(
                caught instanceof Error ? caught.message : "Your signature couldn't be saved.",
            );
        }
    }

    function processed(savedNow: boolean, reason: string | null) {
        setState("idle");
        setNotice(null);

        // A rejection arrives as an error notification too; the alert keeps it in view.
        if (savedNow) {
            router.reload({ only: ["saved_signature"] });
        } else {
            setError(reason ?? "Your signature wasn't saved.");
        }
    }

    return (
        <Paper withBorder radius="sm" p="md">
            {userId && <SignatureProcessedListener userId={userId} onProcessed={processed} />}

            <Stack gap="md">
                <Box>
                    <Title order={4}>My signature</Title>
                    <Text size="xs" c="dimmed">
                        Used to fill your signature boxes when you sign.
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
                                        Drop your PNG to save it
                                    </Text>
                                </Stack>
                            ) : state === "processing" ? (
                                <Stack align="center" gap={4}>
                                    <Loader size="sm" />
                                    <Text size="xs" c="dimmed">
                                        Checking your signature…
                                    </Text>
                                </Stack>
                            ) : saved ? (
                                <Image
                                    src={saved.url}
                                    alt="Your saved signature"
                                    h="100%"
                                    fit="contain"
                                />
                            ) : (
                                <Stack align="center" gap={4}>
                                    <IconSignature size={28} stroke={1.5} color="gray" />
                                    <Text size="xs" c="dimmed">
                                        No signature saved
                                    </Text>
                                </Stack>
                            )}
                        </Center>
                    )}
                </FileDropZone>

                {saved && (
                    <Text size="xs" c="dimmed">
                        Saved {formatDate(saved.uploaded_at)}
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
                        Draw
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
                                {saved ? "Replace" : "Upload PNG"}
                            </Button>
                        )}
                    </FileButton>
                </Group>

                <Text size="xs" c="dimmed">
                    Draw your signature, or drop or upload a PNG of up to 1 MB, {IMAGE_SIZE_LIMIT}.
                    A transparent background works best.
                </Text>
            </Stack>
        </Paper>
    );
}

export default function SignaturesIndex(props: PageProps) {
    const { tab, counts } = props;

    function visit(next: { tab?: Tab; page?: number }) {
        const nextTab = next.tab ?? tab;

        router.get(
            "/signatures",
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
            <PageHeader
                title={props.title}
                description="Documents waiting for your signature, coming your way, and already decided."
            />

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
