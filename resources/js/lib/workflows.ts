import { router } from "@inertiajs/react";
import { modals } from "@mantine/modals";
import i18n from "@/i18n";
import { api } from "@/lib/api";
import { url } from "@/lib/url";
import type { components } from "@/types/api";
export type WorkflowStatus = components["schemas"]["WorkflowStatus"];
export type WorkflowType = components["schemas"]["WorkflowType"];

export const WORKFLOW_STATUSES: Record<WorkflowStatus, { label: string; color: string }> = {
    draft: { label: i18n.t("workflows:workflows.draft"), color: "gray" },
    pending: { label: i18n.t("workflows:workflows.inProgress"), color: "blue" },
    recall_pending: { label: i18n.t("workflows:workflows.recallRequested"), color: "orange" },
    approved: { label: i18n.t("workflows:workflows.approved"), color: "teal" },
    rejected: { label: i18n.t("workflows:workflows.rejected"), color: "red" },
    recalled: { label: i18n.t("workflows:workflows.recalled"), color: "grape" },
    cancelled: { label: i18n.t("workflows:workflows.cancelled"), color: "dark" },
};

export const WORKFLOW_TYPES: Record<WorkflowType, { label: string }> = {
    electronic_signature: { label: i18n.t("workflows:workflows.electronicSignature") },
};

/** "Aisha still needs a signature box", or the same for a few people at once. */
export function describeMissingBoxes(names: string[]): string {
    const [first, second, ...rest] = names;

    if (!first) return i18n.t("workflows:workflows.everySignatoryHasA");
    if (!second) return i18n.t("workflows:workflows.missingOne", { name: first });
    if (rest.length === 0) return i18n.t("workflows:workflows.missingTwo", { first, second });

    return i18n.t("workflows:workflows.missingMany", { first, second, count: rest.length });
}

function confirmStart(subject: string) {
    return new Promise<boolean>((resolve) => {
        modals.openConfirmModal({
            title: i18n.t("workflows:workflows.startThisWorkflow"),
            children: i18n.t("workflows:workflows.willGoToIts", { subject }),
            labels: {
                confirm: i18n.t("workflows:workflows.startWorkflow"),
                cancel: i18n.t("workflows:workflows.notYet"),
            },
            onConfirm: () => resolve(true),
            onCancel: () => resolve(false),
            onClose: () => resolve(false),
        });
    });
}

/**
 * Asks for confirmation, then starts the workflow and goes to its approvals page, where its
 * progress shows. `subject` names it in the confirmation, such as `“Q3 Approval”`. Resolves to
 * whether it started; throws with the server's reason when it can't.
 */
export async function startWorkflow(workflow: { id: string; subject: string }): Promise<boolean> {
    if (!(await confirmStart(workflow.subject))) return false;

    const { data, error } = await api.POST("/workflows/{document_workflow}/start", {
        params: { path: { document_workflow: workflow.id } },
        headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
    });

    if (error || !data) {
        throw new Error(error?.message ?? i18n.t("workflows:workflows.couldNotStartThe"));
    }

    // The server tells the user and the first signatories over Reverb.
    if (data.status === "draft") return false;

    router.visit(
        url.GET("/workflows/{document_workflow}/approvals", {
            params: { path: { document_workflow: workflow.id } },
        }),
    );
    return true;
}

/**
 * Asks for confirmation, then discards the draft. `subject` names it, such as `“Q3 Approval”`.
 * The server flashes the outcome.
 */
export function discardWorkflow(workflow: { id: string; subject: string }) {
    modals.openConfirmModal({
        title: i18n.t("workflows:workflows.discardThisDraft"),
        children: i18n.t("workflows:workflows.willBeThrownAway", { subject: workflow.subject }),
        labels: {
            confirm: i18n.t("workflows:workflows.discardDraft"),
            cancel: i18n.t("workflows:workflows.keepIt"),
        },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(
                url.DELETE("/workflows/{document_workflow}", {
                    params: { path: { document_workflow: workflow.id } },
                }),
                { preserveScroll: true },
            ),
    });
}

const ACTIVITY_LABELS: Record<string, string> = {
    "workflow.created": "created the workflow",
    "workflow.updated": "changed the draft",
    "workflow.fields_placed": "placed the signature boxes",
    "signatory.added": "added a signatory",
    "signatory.removed": "removed a signatory",
    "workflow.started": "started the workflow",
    "workflow.discarded": "discarded the draft",
    "workflow.recalled": "recalled the workflow",
    "workflow.cancelled": "cancelled the workflow",
    "recall.requested": "asked to recall the workflow",
    "recall.approved": "approved the recall",
    "recall.refused": "refused the recall, so the workflow carries on",
    "recall.withdrawn": "withdrew the recall request",
    "participant.approved": "approved and signed",
    "participant.rejected": "rejected the document",
    "level.activated": "completed a level, and the next one started",
    "workflow.approved": "gave the final approval",
    "workflow.signed_document_created": "made the signed copy",
    "workflow.signed_document_failed": "couldn't make the signed copy",
    "reminder.sent": "reminded a signatory",
    "deadline.passed": "noted that a signatory's deadline passed",
};

/** What an audit-log action says happened, to follow the actor's name: "Ada started the workflow". */
export function describeActivity(action: string): string {
    return ACTIVITY_LABELS[action] ?? action;
}
