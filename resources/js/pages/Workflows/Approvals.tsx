import { Link, router } from "@inertiajs/react";
import {
    Anchor,
    Avatar,
    Badge,
    Box,
    Button,
    Grid,
    Group,
    Paper,
    Progress,
    Stack,
    Text,
    Timeline,
    Title,
} from "@mantine/core";
import {
    IconArrowLeft,
    IconCheck,
    IconClockHour4,
    IconFileText,
    IconHistory,
    IconPencilCheck,
    IconPlayerSkipForward,
    IconX,
} from "@tabler/icons-react";
import PageHeader from "@/components/PageHeader";
import { WorkflowStatusBadge, WorkflowTypeBadge } from "@/components/WorkflowBadges";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["WorkflowApprovalsPageProps"];
type Level = PageProps["levels"][number];
type Approver = Level["approvers"][number];

const HISTORY_LABELS: Record<string, string> = {
    "workflow.created": "created the workflow",
    "workflow.started": "started the workflow",
};

function initials(name: string) {
    return name
        .split(/\s+/)
        .map((part) => part[0])
        .slice(0, 2)
        .join("")
        .toUpperCase();
}

function levelRejected(level: Level) {
    return level.approvers.some((approver) => approver.status === "rejected");
}

function LevelBullet({ level }: { level: Level }) {
    if (levelRejected(level)) return <IconX size={14} />;
    if (level.status === "approved") return <IconCheck size={14} />;
    if (level.status === "active") return <IconClockHour4 size={14} />;
    if (level.status === "skipped") return <IconPlayerSkipForward size={14} />;

    return null;
}

function levelColor(level: Level) {
    if (levelRejected(level)) return "red";
    if (level.status === "approved") return "teal";
    if (level.status === "active") return "blue";

    return "gray";
}

function LevelState({ level }: { level: Level }) {
    if (levelRejected(level)) {
        return (
            <Badge size="sm" variant="light" color="red">
                Rejected
            </Badge>
        );
    }

    const labels: Record<Level["status"], string> = {
        pending: "Not reached",
        active: "Waiting for approvals",
        approved: "Approved",
        skipped: "Skipped",
    };

    return (
        <Badge size="sm" variant="light" color={levelColor(level)}>
            {labels[level.status]}
        </Badge>
    );
}

function ApproverDecision({ approver, level }: { approver: Approver; level: Level }) {
    if (approver.status === "approved") {
        return (
            <Badge size="sm" variant="light" color="teal" leftSection={<IconCheck size={12} />}>
                Approved
            </Badge>
        );
    }

    if (approver.status === "rejected") {
        return (
            <Badge size="sm" variant="light" color="red" leftSection={<IconX size={12} />}>
                Rejected
            </Badge>
        );
    }

    return level.status === "active" ? (
        <Badge size="sm" variant="light" color="blue" leftSection={<IconClockHour4 size={12} />}>
            Waiting
        </Badge>
    ) : (
        <Badge size="sm" variant="light" color="gray">
            Not yet
        </Badge>
    );
}

function ApproverRow({ approver, level }: { approver: Approver; level: Level }) {
    const boxes = `${approver.box_count} ${approver.box_count === 1 ? "box" : "boxes"}`;

    return (
        <Paper withBorder radius="sm" p="xs">
            <Group justify="space-between" align="flex-start" wrap="nowrap" gap="sm">
                <Group gap="sm" wrap="nowrap" align="flex-start" style={{ minWidth: 0 }}>
                    <Avatar size="sm" radius="xl">
                        {initials(approver.name)}
                    </Avatar>
                    <Box style={{ minWidth: 0 }}>
                        <Text size="sm" fw={500} lineClamp={1}>
                            {approver.name}
                        </Text>
                        <Text size="xs" c="dimmed" lineClamp={1}>
                            {approver.email} · {boxes}
                            {approver.decided_at && ` · ${formatDate(approver.decided_at)}`}
                        </Text>
                        {approver.rejection_reason && (
                            <Text size="xs" c="red" mt={4}>
                                “{approver.rejection_reason}”
                            </Text>
                        )}
                    </Box>
                </Group>
                <Box style={{ flexShrink: 0 }}>
                    <ApproverDecision approver={approver} level={level} />
                </Box>
            </Group>
        </Paper>
    );
}

function levelDates(level: Level) {
    if (level.completed_at) return `Completed ${formatDate(level.completed_at)}`;
    if (level.activated_at) return `Started ${formatDate(level.activated_at)}`;

    return null;
}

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
                                    {HISTORY_LABELS[entry.action] ?? entry.action}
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
    const reached = levels.filter((level) => level.status !== "pending").length;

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

                        {levels.length === 0 ? (
                            <Text size="sm" c="dimmed">
                                This workflow has no approval levels yet.
                            </Text>
                        ) : (
                            <Timeline active={reached - 1} bulletSize={24} lineWidth={2}>
                                {levels.map((level) => (
                                    <Timeline.Item
                                        key={level.id}
                                        color={levelColor(level)}
                                        bullet={<LevelBullet level={level} />}
                                        title={
                                            <Group gap="xs">
                                                <Text fw={500}>{level.name}</Text>
                                                <LevelState level={level} />
                                            </Group>
                                        }
                                    >
                                        <Stack gap="xs" mt={4}>
                                            {levelDates(level) && (
                                                <Text size="xs" c="dimmed">
                                                    {levelDates(level)}
                                                </Text>
                                            )}
                                            {level.approvers.map((approver) => (
                                                <ApproverRow
                                                    key={approver.participant_id}
                                                    approver={approver}
                                                    level={level}
                                                />
                                            ))}
                                        </Stack>
                                    </Timeline.Item>
                                ))}
                            </Timeline>
                        )}
                    </Stack>
                </Grid.Col>

                <Grid.Col span={{ base: 12, md: 4 }}>
                    <History history={history} />
                </Grid.Col>
            </Grid>
        </Stack>
    );
}
