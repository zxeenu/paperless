import { router } from "@inertiajs/react";
import { Alert, Button, Group, Modal, Stack, Text, Textarea } from "@mantine/core";
import { IconBan } from "@tabler/icons-react";
import { useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type Workflow = components["schemas"]["ApprovalsWorkflow"];

/** An administrator's button to stop someone else's running workflow, with the reason it asks for. */
export function CancelButton({ workflow }: { workflow: Workflow }) {
    const { t } = useTranslation("workflows");

    const [open, setOpen] = useState(false);
    const [reason, setReason] = useState("");
    const [sending, setSending] = useState(false);

    function submit() {
        router.post(
            url.POST("/workflows/{document_workflow}/cancellation", {
                params: { path: { document_workflow: workflow.id } },
            }),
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
                {t("workflowCancellation.cancelWorkflow")}
            </Button>

            <Modal
                opened={open}
                onClose={() => setOpen(false)}
                title={t("workflowCancellation.cancelThisWorkflow")}
            >
                <Stack gap="md">
                    <Text size="sm">
                        {t(
                            workflow.status === "recall_pending"
                                ? "workflowCancellation.stopsClosingRecall"
                                : "workflowCancellation.stops",
                            { name: workflow.name, owner: workflow.created_by.name },
                        )}
                    </Text>
                    <Textarea
                        data-autofocus
                        label={t("workflowCancellation.reason")}
                        placeholder={t("workflowCancellation.suchAsTheWrong")}
                        autosize
                        minRows={3}
                        maxLength={1000}
                        required
                        value={reason}
                        onChange={(event) => setReason(event.currentTarget.value)}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={() => setOpen(false)}>
                            {t("workflowCancellation.keepItRunning")}
                        </Button>
                        <Button
                            color="red"
                            loading={sending}
                            disabled={reason.trim() === ""}
                            onClick={submit}
                        >
                            {t("workflowCancellation.cancelWorkflow")}
                        </Button>
                    </Group>
                </Stack>
            </Modal>
        </>
    );
}

/** Who cancelled the workflow, when and why. */
export function CancellationNotice({ workflow }: { workflow: Workflow }) {
    const { t } = useTranslation("workflows");
    const { cancellation } = workflow;
    if (!cancellation) return null;

    return (
        <Alert color="dark" variant="light" icon={<IconBan size={18} />}>
            <Text size="sm">
                <Trans
                    t={t}
                    i18nKey={
                        cancellation.reason
                            ? "workflowCancellation.noticeWithReason"
                            : "workflowCancellation.notice"
                    }
                    values={{
                        name: cancellation.cancelled_by.name,
                        date: formatDate(cancellation.cancelled_at),
                        reason: cancellation.reason,
                    }}
                    components={{ b: <b /> }}
                />
            </Text>
        </Alert>
    );
}
