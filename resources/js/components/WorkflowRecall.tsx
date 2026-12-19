import { router } from "@inertiajs/react";
import { Alert, Button, Group, Modal, Stack, Text, Textarea } from "@mantine/core";
import { IconArrowBackUp, IconCheck, IconX } from "@tabler/icons-react";
import { useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type Workflow = components["schemas"]["ApprovalsWorkflow"];
type Recall = components["schemas"]["ApprovalsRecall"];

/** The creator's button to take back a running workflow, with the reason it asks for. */
export function RecallButton({ workflow }: { workflow: Workflow }) {
    const { t } = useTranslation("workflows");

    const [open, setOpen] = useState(false);
    const [reason, setReason] = useState("");
    const [sending, setSending] = useState(false);

    function submit() {
        router.post(
            url.POST("/workflows/{document_workflow}/recalls", {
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
                color="grape"
                leftSection={<IconArrowBackUp size={14} />}
                onClick={() => setOpen(true)}
            >
                {t("workflowRecall.recallWorkflow")}
            </Button>

            <Modal
                opened={open}
                onClose={() => setOpen(false)}
                title={t("workflowRecall.recallThisWorkflow")}
            >
                <Stack gap="md">
                    <Text size="sm">
                        {t("workflowRecall.stopsAndItsSignatories", { name: workflow.name })}
                    </Text>
                    <Textarea
                        label={t("workflowRecall.reason")}
                        placeholder={t("workflowRecall.suchAsTheContract")}
                        autosize
                        minRows={3}
                        maxLength={1000}
                        required
                        value={reason}
                        onChange={(event) => setReason(event.currentTarget.value)}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={() => setOpen(false)}>
                            {t("workflowRecall.keepItRunning")}
                        </Button>
                        <Button
                            color="grape"
                            loading={sending}
                            disabled={reason.trim() === ""}
                            onClick={submit}
                        >
                            {t("workflowRecall.recallWorkflow")}
                        </Button>
                    </Group>
                </Stack>
            </Modal>
        </>
    );
}

function DecideRecall({ recall }: { recall: Recall }) {
    const { t } = useTranslation("workflows");

    const [decision, setDecision] = useState<"approve" | "refuse" | null>(null);
    const [comment, setComment] = useState("");
    const [sending, setSending] = useState(false);

    function submit() {
        router.put(
            url.PUT("/workflow-recalls/{document_workflow_recall}", {
                params: { path: { document_workflow_recall: recall.id } },
            }),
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
                    {t("workflowRecall.approveRecall")}
                </Button>
                <Button
                    size="xs"
                    variant="default"
                    leftSection={<IconX size={14} />}
                    onClick={() => setDecision("refuse")}
                >
                    {t("workflowRecall.refuse")}
                </Button>
            </Group>

            <Modal
                opened={decision !== null}
                onClose={() => setDecision(null)}
                title={
                    decision === "approve"
                        ? t("workflowRecall.approveThisRecall")
                        : t("workflowRecall.refuseThisRecall")
                }
            >
                <Stack gap="md">
                    <Text size="sm">
                        {decision === "approve"
                            ? t("workflowRecall.theWorkflowIsRecalled")
                            : t("workflowRecall.theWorkflowCarriesOn")}{" "}
                        {t("workflowRecall.toldEitherWay", { name: recall.requested_by.name })}
                    </Text>
                    <Textarea
                        label={t("workflowRecall.commentForTheRequester")}
                        description={t("workflowRecall.optional")}
                        autosize
                        minRows={2}
                        maxLength={1000}
                        value={comment}
                        onChange={(event) => setComment(event.currentTarget.value)}
                    />
                    <Group justify="flex-end">
                        <Button variant="default" onClick={() => setDecision(null)}>
                            {t("workflowRecall.cancel")}
                        </Button>
                        <Button
                            color={decision === "approve" ? "grape" : "red"}
                            loading={sending}
                            onClick={submit}
                        >
                            {decision === "approve"
                                ? t("workflowRecall.approveRecall")
                                : t("workflowRecall.refuseRecall")}
                        </Button>
                    </Group>
                </Stack>
            </Modal>
        </>
    );
}

/** Where a recall stands: a request waiting for a decision, or the recall that ended it. */
export function RecallNotice({ workflow }: { workflow: Workflow }) {
    const { t } = useTranslation("workflows");

    const { recall, can } = workflow;
    if (!recall) return null;

    if (recall.status === "pending") {
        return (
            <Alert color="orange" variant="light" icon={<IconArrowBackUp size={18} />}>
                <Stack gap="sm">
                    <Text size="sm">
                        <Trans
                            t={t}
                            i18nKey={
                                recall.reason
                                    ? "workflowRecall.pendingWithReason"
                                    : "workflowRecall.pending"
                            }
                            values={{
                                name: recall.requested_by.name,
                                date: formatDate(recall.requested_at),
                                reason: recall.reason,
                            }}
                            components={{ b: <b /> }}
                        />
                    </Text>
                    {can.decide_recall && <DecideRecall recall={recall} />}
                    {can.withdraw_recall && (
                        <Group>
                            <Button
                                size="xs"
                                variant="default"
                                onClick={() =>
                                    router.delete(
                                        url.DELETE("/workflow-recalls/{document_workflow_recall}", {
                                            params: {
                                                path: { document_workflow_recall: recall.id },
                                            },
                                        }),
                                        {
                                            preserveScroll: true,
                                        },
                                    )
                                }
                            >
                                {t("workflowRecall.withdrawRequest")}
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
                <Trans
                    t={t}
                    i18nKey={
                        recall.reason
                            ? "workflowRecall.recalledWithReason"
                            : "workflowRecall.recalled"
                    }
                    values={{ name: recall.requested_by.name, reason: recall.reason }}
                    components={{ b: <b /> }}
                />
                {recall.reviewed_by && (
                    <>
                        {" "}
                        {t(
                            recall.review_comment
                                ? "workflowRecall.approvedByWithComment"
                                : "workflowRecall.approvedBy",
                            { name: recall.reviewed_by.name, comment: recall.review_comment },
                        )}
                    </>
                )}
            </Text>
        </Alert>
    );
}
