import { Link, router } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Badge,
    Box,
    Button,
    Center,
    Grid,
    Group,
    Image,
    Modal,
    Paper,
    Stack,
    Text,
    Textarea,
    Title,
} from "@mantine/core";
import { modals } from "@mantine/modals";
import {
    IconArrowLeft,
    IconCircleCheck,
    IconCircleX,
    IconClockHour4,
    IconFileText,
    IconSignature,
} from "@tabler/icons-react";
import { useState } from "react";
import ApprovalTimeline from "@/components/ApprovalTimeline";
import DocumentId from "@/components/DocumentId";
import PageHeader from "@/components/PageHeader";
import PdfReviewViewer from "@/components/PdfReviewViewer";
import { WorkflowStatusBadge, WorkflowTypeBadge } from "@/components/WorkflowBadges";
import { api } from "@/lib/api";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["WorkflowReviewPageProps"];
type DecisionRequest = components["schemas"]["DecisionRequest"];

async function sendDecision(workflowId: string, body: DecisionRequest) {
    const { error } = await api.POST("/workflows/{document_workflow}/decision", {
        params: { path: { document_workflow: workflowId } },
        headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
        body,
    });

    if (error) {
        const { message } = error as { message?: unknown };
        throw new Error(typeof message === "string" ? message : "Your decision couldn't be saved.");
    }

    router.visit("/signatures");
}

function DecisionState({ participation }: { participation: PageProps["participation"] }) {
    if (participation.status === "approved") {
        return (
            <Alert color="teal" variant="light" icon={<IconCircleCheck size={18} />}>
                You approved this {formatDate(participation.decided_at)}.
            </Alert>
        );
    }

    if (participation.status === "rejected") {
        return (
            <Alert color="red" variant="light" icon={<IconCircleX size={18} />}>
                You rejected this {formatDate(participation.decided_at)}
                {participation.rejection_reason && `: “${participation.rejection_reason}”`}
            </Alert>
        );
    }

    return (
        <Alert color="gray" variant="light" icon={<IconClockHour4 size={18} />}>
            It isn't your turn yet. You'll be notified when {participation.level_name} starts.
        </Alert>
    );
}

function SignaturePreview({ review }: { review: NonNullable<PageProps["electronic_signature"]> }) {
    const pages = [...new Set(review.fields.map((field) => field.page))];
    const boxes = `${review.fields.length} signature ${review.fields.length === 1 ? "box" : "boxes"}`;

    return (
        <Stack gap="xs">
            <Text size="sm" fw={500}>
                Your signature
            </Text>
            <Center
                h={90}
                p="xs"
                style={{
                    border: "1px dashed var(--mantine-color-default-border)",
                    borderRadius: "var(--mantine-radius-sm)",
                    background: review.saved_signature ? "white" : undefined,
                }}
            >
                {review.saved_signature ? (
                    <Image
                        src={review.saved_signature.url}
                        alt="Your saved signature"
                        h="100%"
                        fit="contain"
                    />
                ) : (
                    <IconSignature size={28} stroke={1.5} color="gray" />
                )}
            </Center>
            <Text size="xs" c="dimmed">
                Fills {boxes}
                {pages.length > 0 && ` on page${pages.length === 1 ? "" : "s"} ${pages.join(", ")}`}
                .
            </Text>
            {!review.saved_signature && (
                <Alert color="orange" variant="light" p="xs">
                    <Text size="xs">
                        Save your signature before signing.{" "}
                        <Anchor component={Link} href="/signatures" size="xs">
                            Go to Signatures
                        </Anchor>
                    </Text>
                </Alert>
            )}
        </Stack>
    );
}

function RejectModal({
    opened,
    onClose,
    onReject,
}: {
    opened: boolean;
    onClose: () => void;
    onReject: (reason: string) => Promise<void>;
}) {
    const [reason, setReason] = useState("");
    const [error, setError] = useState<string | null>(null);
    const [sending, setSending] = useState(false);

    async function submit() {
        if (!reason.trim()) {
            setError("Give a reason for rejecting.");
            return;
        }

        setSending(true);
        setError(null);

        try {
            await onReject(reason.trim());
        } catch (caught) {
            setError(caught instanceof Error ? caught.message : "The rejection couldn't be saved.");
        } finally {
            setSending(false);
        }
    }

    return (
        <Modal opened={opened} onClose={onClose} title="Reject this document?">
            <Stack gap="sm">
                <Text size="sm" c="dimmed">
                    Rejecting ends the workflow for everyone. The requester sees your reason.
                </Text>
                <Textarea
                    label="Reason"
                    placeholder="What needs to change?"
                    autosize
                    minRows={3}
                    maxLength={1000}
                    value={reason}
                    onChange={(event) => setReason(event.currentTarget.value)}
                    error={error}
                    data-autofocus
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onClose}>
                        Cancel
                    </Button>
                    <Button color="red" loading={sending} onClick={submit}>
                        Reject
                    </Button>
                </Group>
            </Stack>
        </Modal>
    );
}

function approverCount(levels: PageProps["levels"]) {
    return levels.reduce((count, level) => count + level.approvers.length, 0);
}

function approvedCount(levels: PageProps["levels"]) {
    return levels.reduce(
        (count, level) =>
            count + level.approvers.filter((approver) => approver.status === "approved").length,
        0,
    );
}

export default function WorkflowReview({
    workflow,
    document,
    participation,
    electronic_signature: signing,
    levels,
}: PageProps) {
    const [page, setPage] = useState(signing?.fields[0]?.page ?? 1);
    const [rejecting, setRejecting] = useState(false);
    const [approving, setApproving] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const canApprove = participation.can_decide && (!signing || Boolean(signing.saved_signature));

    function approve() {
        modals.openConfirmModal({
            title: signing ? "Approve and sign?" : "Approve?",
            children: signing
                ? `Your saved signature will fill your ${signing.fields.length === 1 ? "box" : "boxes"} on “${document.original_filename}”.`
                : `You approve “${document.original_filename}”.`,
            labels: { confirm: signing ? "Approve and sign" : "Approve", cancel: "Cancel" },
            confirmProps: { color: "teal" },
            onConfirm: async () => {
                setApproving(true);
                setError(null);

                try {
                    await sendDecision(workflow.id, { decision: "approve" });
                } catch (caught) {
                    setError(
                        caught instanceof Error
                            ? caught.message
                            : "Your approval couldn't be saved.",
                    );
                } finally {
                    setApproving(false);
                }
            },
        });
    }

    return (
        <Stack gap="lg">
            <Anchor component={Link} href="/signatures" size="sm" c="dimmed">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    Signatures
                </Group>
            </Anchor>

            <PageHeader
                title={workflow.name}
                description={`Requested by ${workflow.requested_by} · ${participation.level_name}`}
            />

            <Group gap="xs">
                <WorkflowStatusBadge status={workflow.status} />
                <WorkflowTypeBadge type={workflow.type} />
                <Group gap={4} wrap="nowrap" align="flex-start">
                    <IconFileText size={14} stroke={1.5} color="gray" style={{ marginTop: 3 }} />
                    <Box style={{ minWidth: 0 }}>
                        <Text size="sm" c="dimmed" lineClamp={1}>
                            {document.original_filename}
                        </Text>
                        <DocumentId id={document.id} />
                    </Box>
                </Group>
            </Group>

            <Grid gap="lg">
                <Grid.Col span={{ base: 12, md: 8 }} order={{ base: 2, md: 1 }}>
                    <PdfReviewViewer
                        url={document.url}
                        boxes={signing?.fields ?? []}
                        signatureUrl={signing?.saved_signature?.url}
                        page={page}
                        onPageChange={setPage}
                    />
                </Grid.Col>

                <Grid.Col span={{ base: 12, md: 4 }} order={{ base: 1, md: 2 }}>
                    <Stack gap="lg" pos="sticky" top={80}>
                        <Paper withBorder radius="sm" p="md">
                            <Stack gap="md">
                                <Box>
                                    <Title order={4}>Your decision</Title>
                                    <Group gap="xs" mt={4}>
                                        <Text size="xs" c="dimmed">
                                            {participation.level_name}
                                        </Text>
                                        {participation.can_decide && (
                                            <Badge size="xs" variant="light">
                                                Waiting for you
                                            </Badge>
                                        )}
                                    </Group>
                                </Box>

                                {signing && <SignaturePreview review={signing} />}

                                {error && (
                                    <Alert color="red" variant="light" p="xs">
                                        <Text size="xs">{error}</Text>
                                    </Alert>
                                )}

                                {participation.can_decide ? (
                                    <Stack gap="xs">
                                        <Button
                                            color="teal"
                                            leftSection={<IconSignature size={16} />}
                                            disabled={!canApprove}
                                            loading={approving}
                                            onClick={approve}
                                        >
                                            {signing ? "Approve and sign" : "Approve"}
                                        </Button>
                                        <Button
                                            variant="default"
                                            color="red"
                                            leftSection={<IconCircleX size={16} />}
                                            onClick={() => setRejecting(true)}
                                        >
                                            Reject
                                        </Button>
                                    </Stack>
                                ) : (
                                    <DecisionState participation={participation} />
                                )}
                            </Stack>
                        </Paper>

                        <Paper withBorder radius="sm" p="md">
                            <Stack gap="md">
                                <Group justify="space-between">
                                    <Title order={4}>Approvals</Title>
                                    <Text size="xs" c="dimmed">
                                        {approvedCount(levels)} of {approverCount(levels)} approved
                                    </Text>
                                </Group>
                                <ApprovalTimeline levels={levels} compact />
                            </Stack>
                        </Paper>
                    </Stack>
                </Grid.Col>
            </Grid>

            <RejectModal
                opened={rejecting}
                onClose={() => setRejecting(false)}
                onReject={(reason) => sendDecision(workflow.id, { decision: "reject", reason })}
            />
        </Stack>
    );
}
