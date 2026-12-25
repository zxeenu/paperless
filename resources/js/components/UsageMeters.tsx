import { Box, Group, Progress, SimpleGrid, Stack, Text } from "@mantine/core";
import { useTranslation } from "react-i18next";
import { useWorkflowType } from "@/components/OrderSummary";
import { formatBytes } from "@/lib/format";
import type { components } from "@/types/api";

type Usage = components["schemas"]["UsageDetails"];

function Meter({
    label,
    hint,
    used,
    limit,
    format = String,
}: {
    label: string;
    hint?: string;
    used: number;
    limit: number | null | undefined;
    format?: (value: number) => string;
}) {
    const { t } = useTranslation("billing");
    const share = limit ? Math.min(100, (used / limit) * 100) : 0;

    return (
        <Stack gap={4}>
            <Group justify="space-between" gap="xs">
                <Text size="sm" fw={500}>
                    {label}
                </Text>
                <Text size="sm" c="dimmed">
                    {limit != null
                        ? t("ofLimit", { used: format(used), limit: format(limit) })
                        : t("noLimit", { used: format(used) })}
                </Text>
            </Group>
            {limit != null && (
                <Progress
                    value={share}
                    color={share >= 100 ? "red" : share >= 80 ? "orange" : "teal"}
                />
            )}
            {hint && (
                <Text size="xs" c="dimmed">
                    {hint}
                </Text>
            )}
        </Stack>
    );
}

/** What an organization uses of what its term allows: seats, storage and each workflow type, then
 * what's counted but never limited. */
export default function UsageMeters({ usage }: { usage: Usage }) {
    const { t } = useTranslation("billing");
    const typeLabel = useWorkflowType();

    return (
        <>
            <SimpleGrid cols={{ base: 1, sm: 2 }} spacing="lg">
                <Meter
                    label={t("seats")}
                    hint={t("seatsHint")}
                    used={usage.seats.used}
                    limit={usage.seats.limit}
                />
                <Meter
                    label={t("storage")}
                    hint={t("storageHint")}
                    used={usage.storage_bytes.used}
                    limit={usage.storage_bytes.limit}
                    format={formatBytes}
                />
                {usage.workflows.map((meter) => (
                    <Meter
                        key={meter.workflow_type}
                        label={t("workflowsStarted", { type: typeLabel(meter.workflow_type) })}
                        used={meter.used}
                        limit={meter.limit}
                    />
                ))}
            </SimpleGrid>
            <Group gap="xl">
                <Box>
                    <Text size="xs" c="dimmed">
                        {t("uploads")}
                    </Text>
                    <Text fw={600}>{usage.uploads}</Text>
                </Box>
                <Box>
                    <Text size="xs" c="dimmed">
                        {t("documents")}
                    </Text>
                    <Text fw={600}>{usage.documents}</Text>
                </Box>
            </Group>
        </>
    );
}
