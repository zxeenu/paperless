import { Badge, Group, Text } from "@mantine/core";
import { useTranslation } from "react-i18next";
import type { components } from "@/types/api";

type WorkflowCounts = components["schemas"]["DocumentWorkflowCounts"];

/** A document's workflows, as one badge per status it has any in. */
export default function WorkflowSummary({ counts }: { counts: WorkflowCounts }) {
    const { t } = useTranslation("workflows");

    const statuses = [
        {
            label: t("workflowSummary.draft"),
            count: counts.draft,
            color: "gray",
        },
        {
            label: t("workflowSummary.inProgress"),
            count: counts.pending,
            color: "blue",
        },
        {
            label: t("workflowSummary.recallPending"),
            count: counts.recall_pending,
            color: "orange",
        },
        {
            label: t("workflowSummary.approved"),
            count: counts.approved,
            color: "green",
        },
        {
            label: t("workflowSummary.rejected"),
            count: counts.rejected,
            color: "red",
        },
        {
            label: t("workflowSummary.recalled"),
            count: counts.recalled,
            color: "gray",
        },
        {
            label: t("workflowSummary.cancelled"),
            count: counts.cancelled,
            color: "gray",
        },
    ] as const;

    const populated = statuses.filter((status) => status.count > 0);

    if (populated.length === 0) {
        return (
            <Text size="xs" c="dimmed">
                {t("workflowSummary.noWorkflows")}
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
