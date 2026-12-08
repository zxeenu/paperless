import { router } from "@inertiajs/react";
import { Alert, Button, Group, Modal, Stack, Text, Textarea } from "@mantine/core";
import { IconArrowBackUp, IconCheck, IconX } from "@tabler/icons-react";
import { useState } from "react";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type Workflow = components["schemas"]["ApprovalsWorkflow"];
type Recall = components["schemas"]["ApprovalsRecall"];

/** The creator's button to take back a running workflow, with the reason it asks for. */
export function RecallButton({ workflow }: { workflow: Workflow }) {
    const [open, setOpen] = useState(false);
    const [reason, setReason] = useState("");
    const [sending, setSending] = useState(false);

    function submit() {
        router.post(
            `/workflows/${workflow.id}/recalls`,
            { reason },
            {
                preserveScroll: true,
                onStart: () => setSending(true),
                onFinish: () => setSending(false),
                onSuccess: () => {
                    setOpen(false);
                    setReason("");
                },
            },
        );
    }

    return (
        <>
            <Button
                size="xs"
                variant="light"
                color="grape"
                leftSection={<IconArrowBackUp size={14} />}
                onClick={() => setOpen(true)}
            >
                Recall workflow
            </Button>

            <Modal opened={open} onClose={() => setOpen(false)} title="Recall this workflow?">
                <Stack gap="md">
                    <Text size="sm">
                        “{workflow.name}” stops, and its signatories are told why. Approvals so far
                        are kept in its history. If your organization requires approval for recalls,
                        decisions pause until someone approves or refuses the request.
                    </Text>
                    <Textarea
                        label="Reason"
                        placeholder="Such as: the contract terms changed"
                        autosize
                        minRows={3}
                        maxLength={1000}
                        required
                        value={reason}
                        onChange={(event) => setReason(event.currentTarget.value)}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={() => setOpen(false)}>
                            Keep it running
                        </Button>
                        <Button
                            color="grape"
                            loading={sending}
                            disabled={reason.trim() === ""}
                            onClick={submit}
                        >
                            Recall workflow
                        </Button>
                    </Group>
                </Stack>
            </Modal>
        </>
    );
}

function DecideRecall({ recall }: { recall: Recall }) {
    const [decision, setDecision] = useState<"approve" | "refuse" | null>(null);
    const [comment, setComment] = useState("");
    const [sending, setSending] = useState(false);

    function submit() {
        router.put(
            `/workflow-recalls/${recall.id}`,
            { decision, comment: comment.trim() || null },
            {
                preserveScroll: true,
                onStart: () => setSending(true),
                onFinish: () => setSending(false),
                onSuccess: () => setDecision(null),
            },
        );
    }

    return (
        <>
            <Group gap="xs">
                <Button
                    size="xs"
                    color="grape"
                    leftSection={<IconCheck size={14} />}
                    onClick={() => setDecision("approve")}
                >
                    Approve recall
                </Button>
                <Button
                    size="xs"
                    variant="default"
                    leftSection={<IconX size={14} />}
                    onClick={() => setDecision("refuse")}
                >
                    Refuse
                </Button>
            </Group>

            <Modal
                opened={decision !== null}
                onClose={() => setDecision(null)}
                title={decision === "approve" ? "Approve this recall?" : "Refuse this recall?"}
            >
                <Stack gap="md">
                    <Text size="sm">
                        {decision === "approve"
                            ? "The workflow is recalled and its signatories are told."
                            : "The workflow carries on from where it was, and signatories can decide again."}{" "}
                        {recall.requested_by.name} is told either way.
                    </Text>
                    <Textarea
                        label="Comment for the requester"
                        description="Optional."
                        autosize
                        minRows={2}
                        maxLength={1000}
                        value={comment}
                        onChange={(event) => setComment(event.currentTarget.value)}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={() => setDecision(null)}>
                            Cancel
                        </Button>
                        <Button
                            color={decision === "approve" ? "grape" : "red"}
                            loading={sending}
                            onClick={submit}
                        >
                            {decision === "approve" ? "Approve recall" : "Refuse recall"}
                        </Button>
                    </Group>
                </Stack>
            </Modal>
        </>
    );
}

/** Where a recall stands: a request waiting for a decision, or the recall that ended it. */
export function RecallNotice({ workflow }: { workflow: Workflow }) {
    const { recall, can } = workflow;
    if (!recall) return null;

    if (recall.status === "pending") {
        return (
            <Alert color="orange" variant="light" icon={<IconArrowBackUp size={18} />}>
                <Stack gap="sm">
                    <Text size="sm">
                        <b>{recall.requested_by.name}</b> asked to recall this workflow on{" "}
                        {formatDate(recall.requested_at)}
                        {recall.reason && <>: “{recall.reason}”</>}. Decisions are paused until
                        someone allowed to decide recalls approves or refuses.
                    </Text>
                    {can.decide_recall && <DecideRecall recall={recall} />}
                    {can.withdraw_recall && (
                        <Group>
                            <Button
                                size="xs"
                                variant="default"
                                onClick={() =>
                                    router.delete(`/workflow-recalls/${recall.id}`, {
                                        preserveScroll: true,
                                    })
                                }
                            >
                                Withdraw request
                            </Button>
                        </Group>
                    )}
                </Stack>
            </Alert>
        );
    }

    return (
        <Alert color="grape" variant="light" icon={<IconArrowBackUp size={18} />}>
            <Text size="sm">
                <b>{recall.requested_by.name}</b> recalled this workflow
                {recall.reason && <>: “{recall.reason}”</>}.
                {recall.reviewed_by && (
                    <>
                        {" "}
                        {recall.reviewed_by.name} approved the recall
                        {recall.review_comment && <>: “{recall.review_comment}”</>}.
                    </>
                )}
            </Text>
        </Alert>
    );
}
