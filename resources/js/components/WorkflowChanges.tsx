import { useEchoPresence } from "@laravel/echo-react";
import { useCallbackRef } from "@mantine/hooks";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";

type OnChange = (workflowId: string) => void;

function Listener({ tenantId, onChange }: { tenantId: string; onChange: OnChange }) {
    // The latest callback, without resubscribing whenever the page re-renders.
    const changed = useCallbackRef(onChange);

    useEchoPresence<{ workflow_id: string }>(
        `tenants.${tenantId}.workflows`,
        ".WorkflowChanged",
        (event) => changed(event.workflow_id),
    );

    return null;
}

/**
 * Calls `onChange` with a workflow's id whenever something about one in the organization
 * changes: a decision, a start, a recall, a change of signatories and so on. Only the id
 * arrives; the page fetches what its viewer may see.
 */
export default function WorkflowChanges({ onChange }: { onChange: OnChange }) {
    const { tenant_id: tenantId } = useSharedPageProps();

    return tenantId ? <Listener key={tenantId} tenantId={tenantId} onChange={onChange} /> : null;
}
