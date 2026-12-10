import { router } from "@inertiajs/react";
import { Alert, Button, Group, Modal, Stack, Text, Textarea } from "@mantine/core";
import { IconBan } from "@tabler/icons-react";
import { useState } from "react";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type Workflow = components["schemas"]["ApprovalsWorkflow"];

/** An administrator's button to stop someone else's running workflow, with the reason it asks for. */
export function CancelButton({ workflow }: { workflow: Workflow }) {
    const [open, setOpen] = useState(false);
    const [reason, setReason] = useState("");
    const [sending, setSending] = useState(false);

    function submit() {
        router.post(
            `/workflows/${workflow.id}/cancellation`,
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
                color="red"
                leftSection={<IconBan size={14} />}
                onClick={() => setOpen(true)}
            >
                Cancel workflow
            </Button>

            <Modal opened={open} onClose={() => setOpen(false)} title="Cancel this workflow?">
                <Stack gap="md">
                    <Text size="sm">
                        “{workflow.name}” stops for good, and {workflow.created_by.name} and its
                        signatories are told why. Approvals so far stay in its history
                        {workflow.status === "recall_pending" &&
                            ", and the recall request waiting on it is closed"}
                        . Its document is free for a new workflow.
                    </Text>
                    <Textarea
                        label="Reason"
                        placeholder="Such as: the wrong document was sent for signing"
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
                            color="red"
                            loading={sending}
                            disabled={reason.trim() === ""}
                            onClick={submit}
                        >
                            Cancel workflow
                        </Button>
                    </Group>
                </Stack>
            </Modal>
        </>
    );
}

/** Who cancelled the workflow, when and why. */
export function CancellationNotice({ workflow }: { workflow: Workflow }) {
    const { cancellation } = workflow;
    if (!cancellation) return null;

    return (
        <Alert color="dark" variant="light" icon={<IconBan size={18} />}>
            <Text size="sm">
                <b>{cancellation.cancelled_by.name}</b> cancelled this workflow on{" "}
                {formatDate(cancellation.cancelled_at)}
                {cancellation.reason && <>: “{cancellation.reason}”</>}.
            </Text>
        </Alert>
    );
}
