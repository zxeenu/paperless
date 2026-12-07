import { router } from "@inertiajs/react";
import { useEcho } from "@laravel/echo-react";
import {
    Alert,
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
    IconInbox,
    IconPencil,
    IconSignature,
    IconUpload,
} from "@tabler/icons-react";
import { useEffect, useState } from "react";
import { useImpersonating } from "@/components/ImpersonationBanner";
import PageHeader from "@/components/PageHeader";
import { WorkflowTypeBadge } from "@/components/WorkflowBadges";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { api } from "@/lib/api";
import { formatDate } from "@/lib/format";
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
            <Tooltip label="Signing isn't available yet">
                {/* A disabled button gets no pointer events, so the tooltip needs a wrapper. */}
                <span>
                    <Button size="xs" variant="light" disabled>
                        Review and sign
                    </Button>
                </span>
            </Tooltip>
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
                            <Text size="sm" fw={500} lineClamp={1}>
                                {request.document.original_filename}
                            </Text>
                            <Text size="xs" c="dimmed" lineClamp={1}>
                                {request.workflow.name} · {request.level_name} · from{" "}
                                {request.requested_by.name}
                            </Text>
                        </Box>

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

                <Box style={{ flexShrink: 0 }}>
                    <RequestState request={request} tab={tab} />
                </Box>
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

    const { data: upload, error } = await api.POST("/signatures/upload/start", {
        headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
    });

    if (error || !upload) {
        throw new Error("Your signature couldn't be uploaded.");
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
    onProcessed: (saved: boolean) => void;
}) {
    useEcho<{ saved: boolean }>(`users.${userId}`, ".SignatureProcessed", (event) =>
        onProcessed(event.saved),
    );

    return null;
}

function SavedSignatureCard({ saved }: { saved: PageProps["saved_signature"] }) {
    const { user_id: userId } = useSharedPageProps();
    const impersonating = useImpersonating();
    const [state, setState] = useState<UploadState>("idle");
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        if (state !== "processing") return;

        const timer = window.setTimeout(() => {
            setState("idle");
            setError("Your signature is taking a while to check. Refresh the page in a moment.");
        }, PROCESSING_TIMEOUT_MS);

        return () => window.clearTimeout(timer);
    }, [state]);

    async function choose(file: File | null) {
        if (!file) return;

        setState("uploading");
        setError(null);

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

    function processed(savedNow: boolean) {
        setState("idle");

        // A rejection arrives as an error notification too; the alert keeps it in view.
        if (savedNow) {
            router.reload({ only: ["saved_signature"] });
        } else {
            setError("Signatures must be PNG images of 1 MB or less.");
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

                <Center
                    h={120}
                    p="xs"
                    style={{
                        border: "1px dashed var(--mantine-color-default-border)",
                        borderRadius: "var(--mantine-radius-sm)",
                        // Signatures are usually dark ink on a transparent background.
                        background: saved ? "white" : undefined,
                    }}
                >
                    {state === "processing" ? (
                        <Stack align="center" gap={4}>
                            <Loader size="sm" />
                            <Text size="xs" c="dimmed">
                                Checking your signature…
                            </Text>
                        </Stack>
                    ) : saved ? (
                        <Image src={saved.url} alt="Your saved signature" h="100%" fit="contain" />
                    ) : (
                        <Stack align="center" gap={4}>
                            <IconSignature size={28} stroke={1.5} color="gray" />
                            <Text size="xs" c="dimmed">
                                No signature saved
                            </Text>
                        </Stack>
                    )}
                </Center>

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

                <Group grow>
                    <Tooltip label="Drawing a signature isn't available yet">
                        <Button
                            variant="default"
                            size="xs"
                            leftSection={<IconPencil size={14} />}
                            disabled
                        >
                            Draw
                        </Button>
                    </Tooltip>
                    <Tooltip
                        label="Only the user themselves can change their signature"
                        disabled={!impersonating}
                    >
                        {/* A disabled button gets no pointer events, so the tooltip needs a wrapper. */}
                        <span style={{ display: "flex" }}>
                            <FileButton
                                onChange={choose}
                                accept="image/png"
                                disabled={impersonating}
                            >
                                {(props) => (
                                    <Button
                                        {...props}
                                        variant={saved ? "default" : "filled"}
                                        size="xs"
                                        fullWidth
                                        leftSection={<IconUpload size={14} />}
                                        loading={state !== "idle"}
                                        disabled={impersonating}
                                    >
                                        {saved ? "Replace" : "Upload PNG"}
                                    </Button>
                                )}
                            </FileButton>
                        </span>
                    </Tooltip>
                </Group>

                <Text size="xs" c="dimmed">
                    PNG only, up to 1 MB. A transparent background works best.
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
