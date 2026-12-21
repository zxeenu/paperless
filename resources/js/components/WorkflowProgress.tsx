import { Group, Progress, Stack, Text } from "@mantine/core";
import { useTranslation } from "react-i18next";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type Workflow = components["schemas"]["WorkflowListItem"];

/** Where a workflow stands: not started, how far through its levels, or when it finished. */
export default function WorkflowProgress({ workflow }: { workflow: Workflow }) {
    const { t } = useTranslation("workflows");

    const { status, signatory_count: signatories, approved_count: approved } = workflow;

    if (status === "draft") {
        return (
            <Text size="sm" c="dimmed">
                {t("workflowProgress.notStarted", { count: workflow.level_count })}
            </Text>
        );
    }

    if (status === "approved") {
        return (
            <Text size="sm" c="dimmed">
                {t("workflowProgress.completed", {
                    completedAt: formatDate(workflow.completed_at),
                })}
            </Text>
        );
    }

    return (
        <Stack gap={4} miw={160}>
            {/* The level's name has a line of its own: beside the count, a name in another
                script ran into it. */}
            <div>
                <Text size="sm" lineClamp={1}>
                    {workflow.current_level !== null && workflow.current_level !== undefined
                        ? t("workflowProgress.levelOf", {
                              currentLevel: workflow.current_level,
                              levelCount: workflow.level_count,
                          })
                        : "—"}
                </Text>
                {workflow.current_level_name && (
                    <Text size="xs" c="dimmed" lineClamp={1}>
                        {workflow.current_level_name}
                    </Text>
                )}
            </div>
            <Group gap="xs" wrap="nowrap">
                <Progress
                    value={signatories ? (approved / signatories) * 100 : 0}
                    size="sm"
                    radius="xl"
                    style={{ flex: 1 }}
                />
                <Text size="xs" c="dimmed" style={{ whiteSpace: "nowrap" }}>
                    {t("workflowProgress.signed", { approved, signatories })}
                </Text>
            </Group>
        </Stack>
    );
}
