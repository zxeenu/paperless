import { Link, router } from "@inertiajs/react";
import {
    Anchor,
    Box,
    Button,
    Grid,
    Group,
    Paper,
    Progress,
    Stack,
    Text,
    Title,
} from "@mantine/core";
import { IconArrowLeft, IconFileText, IconHistory, IconPencilCheck } from "@tabler/icons-react";
import ApprovalTimeline from "@/components/ApprovalTimeline";
import PageHeader from "@/components/PageHeader";
import { WorkflowStatusBadge, WorkflowTypeBadge } from "@/components/WorkflowBadges";
import { formatDate } from "@/lib/format";
import { describeActivity } from "@/lib/workflows";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["WorkflowApprovalsPageProps"];

function Summary({ workflow, levels }: Pick<PageProps, "workflow" | "levels">) {
    const approvers = levels.flatMap((level) => level.approvers);
    const approved = approvers.filter((approver) => approver.status === "approved").length;
    const levelCount = levels.length;

    const where =
        workflow.status === "draft"
            ? "Not started yet"
            : workflow.current_level
              ? `Level ${workflow.current_level} of ${levelCount}`
              : workflow.completed_at
                ? `Finished ${formatDate(workflow.completed_at)}`
                : "—";

    return (
        <Paper withBorder radius="sm" p="md">
            <Stack gap="xs">
                <Group justify="space-between">
                    <Text size="sm" fw={500}>
                        {approved} of {approvers.length} approved
                    </Text>
                    <Text size="sm" c="dimmed">
                        {where}
                    </Text>
                </Group>
                <Progress
                    value={approvers.length ? (approved / approvers.length) * 100 : 0}
                    color={workflow.status === "rejected" ? "red" : "teal"}
                    radius="xl"
                />
            </Stack>
        </Paper>
    );
}

function History({ history }: Pick<PageProps, "history">) {
    return (
        <Paper withBorder radius="sm" p="md">
            <Stack gap="sm">
                <Group gap="xs">
                    <IconHistory size={18} stroke={1.5} />
                    <Title order={5}>History</Title>
                </Group>

                {history.length === 0 ? (
                    <Text size="sm" c="dimmed">
                        Nothing has happened yet.
                    </Text>
                ) : (
                    <Stack gap="sm">
                        {history.map((entry) => (
                            <Box key={entry.id}>
                                <Text size="sm">
                                    <Text span fw={500}>
                                        {entry.actor_name ?? "Paperless"}
                                    </Text>{" "}
                                    {describeActivity(entry.action)}
                                </Text>
                                {entry.impersonator_name && (
                                    <Text size="xs" c="orange">
                                        Done by {entry.impersonator_name}, impersonating
                                    </Text>
                                )}
                                <Text size="xs" c="dimmed">
                                    {formatDate(entry.created_at)}
                                </Text>
                            </Box>
                        ))}
                    </Stack>
                )}
            </Stack>
        </Paper>
    );
}

export default function WorkflowApprovals({ workflow, levels, history }: PageProps) {
    return (
        <Stack gap="lg">
            <Anchor component={Link} href="/workflows" size="sm" c="dimmed">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    Workflows
                </Group>
            </Anchor>

            <PageHeader
                title={workflow.name}
                description={`Created by ${workflow.created_by.name} on ${formatDate(workflow.created_at)}`}
                actions={
                    workflow.status === "draft" && (
                        <Button
                            size="xs"
                            variant="light"
                            leftSection={<IconPencilCheck size={14} />}
                            onClick={() =>
                                router.visit(`/workflows/${workflow.id}/signature-placement`)
                            }
                        >
                            Continue signature placement
                        </Button>
                    )
                }
            />

            <Group gap="xs">
                <WorkflowStatusBadge status={workflow.status} />
                <WorkflowTypeBadge type={workflow.type} />
                <Group gap={4} wrap="nowrap">
                    <IconFileText size={14} stroke={1.5} color="gray" />
                    <Text size="sm" c="dimmed" lineClamp={1}>
                        {workflow.document.original_filename}
                    </Text>
                </Group>
            </Group>

            <Grid gap="lg">
                <Grid.Col span={{ base: 12, md: 8 }}>
                    <Stack gap="lg">
                        <Summary workflow={workflow} levels={levels} />

                        <ApprovalTimeline levels={levels} />
                    </Stack>
                </Grid.Col>

                <Grid.Col span={{ base: 12, md: 4 }}>
                    <History history={history} />
                </Grid.Col>
            </Grid>
        </Stack>
    );
}
