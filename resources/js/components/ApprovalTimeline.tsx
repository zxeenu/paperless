import {
    ActionIcon,
    Avatar,
    Badge,
    Box,
    Button,
    CopyButton,
    Group,
    Paper,
    Stack,
    Text,
    Timeline,
    Tooltip,
} from "@mantine/core";
import {
    IconCheck,
    IconClockHour4,
    IconCopy,
    IconPlayerSkipForward,
    IconShieldCheck,
    IconUserMinus,
    IconUserPlus,
    IconX,
} from "@tabler/icons-react";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type Level = components["schemas"]["ApprovalLevel"];
type Approver = components["schemas"]["Approver"];

function initials(name: string) {
    return name
        .split(/\s+/)
        .map((part) => part[0])
        .slice(0, 2)
        .join("")
        .toUpperCase();
}

/** Whether people can still join the level or leave it: it hasn't finished. */
function unfinished(level: Level) {
    return level.status === "pending" || level.status === "active";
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

function CopyEmail({ email }: { email: string }) {
    return (
        <CopyButton value={email} timeout={1500}>
            {({ copied, copy }) => (
                <Tooltip label={copied ? "Copied" : "Copy email"} withArrow openDelay={300}>
                    <ActionIcon
                        size="xs"
                        variant="subtle"
                        color={copied ? "teal" : "gray"}
                        onClick={copy}
                        aria-label={`Copy ${email}`}
                    >
                        {copied ? <IconCheck size={12} /> : <IconCopy size={12} />}
                    </ActionIcon>
                </Tooltip>
            )}
        </CopyButton>
    );
}

function ApproverRow({
    approver,
    level,
    compact,
    isYou,
    onRemove,
}: {
    approver: Approver;
    level: Level;
    compact: boolean;
    isYou: boolean;
    onRemove?: () => void;
}) {
    const waiting = approver.status === "pending" && unfinished(level);
    const boxes = `${approver.box_count} ${approver.box_count === 1 ? "box" : "boxes"}`;

    return (
        <Paper
            withBorder={!compact}
            radius="sm"
            p={compact ? 0 : "xs"}
            bg={isYou && !compact ? "var(--mantine-color-blue-light)" : undefined}
        >
            <Group justify="space-between" align="flex-start" wrap="nowrap" gap="sm">
                <Group gap="sm" wrap="nowrap" align="flex-start" style={{ minWidth: 0 }}>
                    <Avatar size="sm" radius="xl">
                        {initials(approver.name)}
                    </Avatar>
                    <Box style={{ minWidth: 0 }}>
                        <Text size="sm" fw={500} lineClamp={1}>
                            {approver.name}
                            {approver.identity_confirmed_with && (
                                <Tooltip
                                    label={
                                        approver.identity_confirmed_with === "two_factor"
                                            ? "Confirmed it was them with a two-factor code"
                                            : "Confirmed it was them with their password"
                                    }
                                >
                                    <IconShieldCheck
                                        size={14}
                                        color="var(--mantine-color-teal-6)"
                                        style={{ marginLeft: 4, verticalAlign: "-2px" }}
                                        aria-label="Identity confirmed"
                                    />
                                </Tooltip>
                            )}
                            {isYou && (
                                <Text span size="xs" c="dimmed">
                                    {" "}
                                    (you)
                                </Text>
                            )}
                        </Text>
                        {compact ? (
                            <Text size="xs" c="dimmed" lineClamp={1}>
                                {approver.decided_at ? formatDate(approver.decided_at) : null}
                            </Text>
                        ) : (
                            <Group gap={4} wrap="nowrap">
                                <Text size="xs" c="dimmed" truncate>
                                    {approver.email}
                                </Text>
                                <CopyEmail email={approver.email} />
                                <Text size="xs" c="dimmed" style={{ whiteSpace: "nowrap" }}>
                                    {`· ${boxes}${approver.decided_at ? ` · ${formatDate(approver.decided_at)}` : ""}`}
                                </Text>
                            </Group>
                        )}
                        {approver.rejection_reason && (
                            <Text size="xs" c="red" mt={4}>
                                “{approver.rejection_reason}”
                            </Text>
                        )}
                    </Box>
                </Group>
                <Group gap={6} wrap="nowrap" style={{ flexShrink: 0 }}>
                    {waiting && approver.cant_sign && (
                        <Tooltip
                            multiline
                            w={260}
                            label={`${approver.name} ${
                                approver.cant_sign === "not_member"
                                    ? "was removed from the organization"
                                    : "had their account disabled"
                            }, so they can't sign. The workflow waits on them until someone adds a signatory in their place, or removes them.`}
                        >
                            <Badge size="sm" variant="light" color="red">
                                {approver.cant_sign === "not_member"
                                    ? "Can't sign: removed"
                                    : "Can't sign: disabled"}
                            </Badge>
                        </Tooltip>
                    )}
                    {!compact && waiting && approver.box_count === 0 && (
                        <Badge size="sm" variant="light" color="orange">
                            Needs signature boxes
                        </Badge>
                    )}
                    <ApproverDecision approver={approver} level={level} />
                    {onRemove && waiting && (
                        <Tooltip label={`Remove ${approver.name}`}>
                            <Button
                                size="compact-xs"
                                variant="subtle"
                                color="red"
                                onClick={onRemove}
                                aria-label={`Remove ${approver.name}`}
                            >
                                <IconUserMinus size={14} />
                            </Button>
                        </Tooltip>
                    )}
                </Group>
            </Group>
        </Paper>
    );
}

function levelDates(level: Level) {
    if (level.completed_at) return `Completed ${formatDate(level.completed_at)}`;
    if (level.activated_at) return `Started ${formatDate(level.activated_at)}`;

    return null;
}

/**
 * A workflow's levels in order: who has approved, who is approving now, and who comes later.
 * `compact` drops emails and boxes, for a sidebar. With `onRemove` and `onAdd`, unfinished levels
 * offer removing who hasn't decided and adding someone.
 */
export default function ApprovalTimeline({
    levels,
    compact = false,
    onRemove,
    onAdd,
}: {
    levels: Level[];
    compact?: boolean;
    onRemove?: (approver: Approver, level: Level) => void;
    onAdd?: (level: Level) => void;
}) {
    const { user_id: userId } = useSharedPageProps();
    const reached = levels.filter(
        (level) => level.status === "approved" || level.status === "active",
    ).length;

    if (levels.length === 0) {
        return (
            <Text size="sm" c="dimmed">
                This workflow has no approval levels yet.
            </Text>
        );
    }

    return (
        <Timeline active={reached - 1} bulletSize={compact ? 20 : 24} lineWidth={2}>
            {levels.map((level) => (
                <Timeline.Item
                    key={level.id}
                    color={levelColor(level)}
                    bullet={<LevelBullet level={level} />}
                    title={
                        <Group gap="xs">
                            <Text fw={500} size={compact ? "sm" : undefined}>
                                {level.name}
                            </Text>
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
                                compact={compact}
                                isYou={approver.user_id === userId}
                                onRemove={onRemove && (() => onRemove(approver, level))}
                            />
                        ))}
                        {onAdd && unfinished(level) && (
                            <Group>
                                <Button
                                    size="compact-xs"
                                    variant="subtle"
                                    leftSection={<IconUserPlus size={14} />}
                                    onClick={() => onAdd(level)}
                                >
                                    Add signatory
                                </Button>
                            </Group>
                        )}
                    </Stack>
                </Timeline.Item>
            ))}
        </Timeline>
    );
}
