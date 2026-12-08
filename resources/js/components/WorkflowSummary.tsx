import { Badge, Group, Text } from "@mantine/core";
import type { components } from "@/types/api";

type WorkflowCounts = components["schemas"]["DocumentWorkflowCounts"];

/** A document's workflows, as one badge per status it has any in. */
export default function WorkflowSummary({ counts }: { counts: WorkflowCounts }) {
    const statuses = [
        {
            label: "Draft",
            count: counts.draft,
            color: "gray",
        },
        {
            label: "In progress",
            count: counts.pending,
            color: "blue",
        },
        {
            label: "Recall pending",
            count: counts.recall_pending,
            color: "orange",
        },
        {
            label: "Approved",
            count: counts.approved,
            color: "green",
        },
        {
            label: "Rejected",
            count: counts.rejected,
            color: "red",
        },
        {
            label: "Recalled",
            count: counts.recalled,
            color: "gray",
        },
        {
            label: "Cancelled",
            count: counts.cancelled,
            color: "gray",
        },
    ] as const;

    const populated = statuses.filter((status) => status.count > 0);

    if (populated.length === 0) {
        return (
            <Text size="xs" c="dimmed">
                No workflows
            </Text>
        );
    }

    return (
        <Group gap={5} wrap="wrap">
            {populated.map((status) => (
                <Badge key={status.label} size="sm" variant="light" color={status.color}>
                    {status.label} · {status.count}
                </Badge>
            ))}
        </Group>
    );
}
