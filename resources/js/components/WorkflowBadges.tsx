import { Badge } from "@mantine/core";
import { IconSignature } from "@tabler/icons-react";
import {
    WORKFLOW_STATUSES,
    WORKFLOW_TYPES,
    type WorkflowStatus,
    type WorkflowType,
} from "@/lib/workflows";

const TYPE_ICONS: Record<WorkflowType, typeof IconSignature> = {
    electronic_signature: IconSignature,
};

export function WorkflowTypeBadge({ type }: { type: WorkflowType }) {
    const Icon = TYPE_ICONS[type];

    return (
        <Badge variant="outline" color="gray" size="sm" leftSection={<Icon size={12} />}>
            {WORKFLOW_TYPES[type].label}
        </Badge>
    );
}

export function WorkflowStatusBadge({ status }: { status: WorkflowStatus }) {
    const { label, color } = WORKFLOW_STATUSES[status];

    return (
        <Badge variant="light" color={color} size="sm">
            {label}
        </Badge>
    );
}
