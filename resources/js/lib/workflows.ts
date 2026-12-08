import { modals } from "@mantine/modals";
import { api } from "@/lib/api";
import type { components } from "@/types/api";

export type WorkflowStatus = components["schemas"]["WorkflowStatus"];
export type WorkflowType = components["schemas"]["WorkflowType"];

export const WORKFLOW_STATUSES: Record<WorkflowStatus, { label: string; color: string }> = {
    draft: { label: "Draft", color: "gray" },
    pending: { label: "In progress", color: "blue" },
    recall_pending: { label: "Recall requested", color: "orange" },
    approved: { label: "Approved", color: "teal" },
    rejected: { label: "Rejected", color: "red" },
    recalled: { label: "Recalled", color: "grape" },
    cancelled: { label: "Cancelled", color: "dark" },
};

export const WORKFLOW_TYPES: Record<WorkflowType, { label: string }> = {
    electronic_signature: { label: "Electronic signature" },
};

/** "Aisha still needs a signature box", or the same for a few people at once. */
export function describeMissingBoxes(names: string[]): string {
    const [first, second, ...rest] = names;

    if (!first) return "Every signatory has a signature box.";
    if (!second) return `${first} still needs a signature box.`;
    if (rest.length === 0) return `${first} and ${second} still need signature boxes.`;

    return `${first}, ${second} and ${rest.length} ${rest.length === 1 ? "other" : "others"} still need signature boxes.`;
}

function confirmStart(subject: string) {
    return new Promise<boolean>((resolve) => {
        modals.openConfirmModal({
            title: "Start this workflow?",
            children: `${subject} will go to its first level of signatories. Levels and signature boxes can't be changed once it has started.`,
            labels: { confirm: "Start workflow", cancel: "Not yet" },
            onConfirm: () => resolve(true),
            onCancel: () => resolve(false),
            onClose: () => resolve(false),
        });
    });
}

/**
 * Asks for confirmation, then starts the workflow. `subject` names it in the confirmation,
 * such as `“Q3 Approval”`. Resolves to whether it started; throws with the server's reason
 * when it can't.
 */
export async function startWorkflow(workflow: { id: string; subject: string }): Promise<boolean> {
    if (!(await confirmStart(workflow.subject))) return false;

    const { data, error } = await api.POST("/workflows/{document_workflow}/start", {
        params: { path: { document_workflow: workflow.id } },
        headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
    });

    if (error || !data) {
        throw new Error(error?.message ?? "Could not start the workflow.");
    }

    // The server tells the user and the first signatories over Reverb.
    return data.status !== "draft";
}

const ACTIVITY_LABELS: Record<string, string> = {
    "workflow.created": "created the workflow",
    "workflow.started": "started the workflow",
    "participant.approved": "approved and signed",
    "participant.rejected": "rejected the document",
    "level.activated": "completed a level, and the next one started",
    "workflow.approved": "gave the final approval",
    "workflow.signed_document_created": "made the signed copy",
};

/** What an audit-log action says happened, to follow the actor's name: "Ada started the workflow". */
export function describeActivity(action: string): string {
    return ACTIVITY_LABELS[action] ?? action;
}
