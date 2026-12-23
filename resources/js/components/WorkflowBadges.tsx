import { Link } from "@inertiajs/react";
import {
    Anchor,
    Badge,
    Chip,
    Group,
    ScrollArea,
    SegmentedControl,
    Select,
    Stack,
    Text,
    Tooltip,
} from "@mantine/core";
import { IconAlarm, IconArrowsSort, IconFileText, IconSignature } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import {
    HAS_WORKFLOW_TYPES,
    WORKFLOW_STATUSES,
    WORKFLOW_TYPES,
    type WorkflowStatus,
    type WorkflowType,
} from "@/lib/workflows";
import type { components } from "@/types/api";

const TYPE_ICONS: Record<WorkflowType, typeof IconSignature> = {
    electronic_signature: IconSignature,
};

/** Short labels that are never cut: the table or row gives up room elsewhere instead. */
const WHOLE = { minWidth: "max-content" };

/**
 * The workflow's type; `compact` shows its icon alone, named by a tooltip, for tables. Shown only
 * once there's more than one type, unless `always` (a workflow's properties).
 */
export function WorkflowTypeBadge({
    type,
    compact = false,
    always = false,
}: {
    type: WorkflowType;
    compact?: boolean;
    always?: boolean;
}) {
    const Icon = TYPE_ICONS[type];

    if (!HAS_WORKFLOW_TYPES && !always) return null;

    if (compact) {
        return (
            <Tooltip label={WORKFLOW_TYPES[type].label} withArrow>
                <Badge
                    variant="outline"
                    color="gray"
                    size="sm"
                    circle
                    aria-label={WORKFLOW_TYPES[type].label}
                >
                    <Icon size={12} style={{ display: "block" }} />
                </Badge>
            </Tooltip>
        );
    }

    return (
        <Badge
            variant="outline"
            color="gray"
            size="sm"
            leftSection={<Icon size={12} />}
            style={WHOLE}
        >
            {WORKFLOW_TYPES[type].label}
        </Badge>
    );
}

export function WorkflowStatusBadge({ status }: { status: WorkflowStatus }) {
    const { label, color } = WORKFLOW_STATUSES[status];

    return (
        <Badge variant="light" color={color} size="sm" style={WHOLE}>
            {label}
        </Badge>
    );
}

const HOUR_MS = 60 * 60 * 1000;

/** `ms` as the largest whole unit that reads naturally: minutes, then hours up to two days, then days. */
function span(ms: number): { unit: "minutes" | "hours" | "days"; count: number } {
    if (ms < HOUR_MS) return { unit: "minutes", count: Math.max(1, Math.floor(ms / 60_000)) };
    if (ms < 48 * HOUR_MS) return { unit: "hours", count: Math.floor(ms / HOUR_MS) };

    return { unit: "days", count: Math.floor(ms / (24 * HOUR_MS)) };
}

/** Whether a deadline has run out. */
export function isOverdue(deadlineAt: string | null | undefined): boolean {
    return Boolean(deadlineAt) && new Date(deadlineAt as string).getTime() < Date.now();
}

/**
 * How long is left to sign ("Due in 5h"), or how long ago it ran out ("Overdue by 1 day"):
 * grey with time to spare, orange within a day, red once overdue. Its exact time on hover.
 */
export function DeadlineBadge({ deadlineAt }: { deadlineAt: string | null | undefined }) {
    const { t } = useTranslation("workflows");
    if (!deadlineAt) return null;

    const left = new Date(deadlineAt).getTime() - Date.now();
    const { unit, count } = span(Math.abs(left));
    const color = left < 0 ? "red" : left < 24 * HOUR_MS ? "orange" : "gray";
    const label =
        left < 0
            ? t(`deadline.overdueBy.${unit}`, { count })
            : t(`deadline.dueIn.${unit}`, { count });

    return (
        <Tooltip label={t("deadline.exactly", { at: formatDate(deadlineAt) })} withArrow>
            <Badge
                variant={left < 0 ? "filled" : "light"}
                color={color}
                size="sm"
                leftSection={<IconAlarm size={12} />}
                style={{ ...WHOLE, flexShrink: 0 }}
            >
                {label}
            </Badge>
        </Tooltip>
    );
}

/** Narrows a workflow list to the overdue ones; shown while any are, or while it's on. */
export function OverdueToggle({
    count,
    checked,
    onChange,
}: {
    count: number;
    checked: boolean;
    onChange: (checked: boolean) => void;
}) {
    const { t } = useTranslation("workflows");
    if (count === 0 && !checked) return null;

    return (
        <Chip
            checked={checked}
            onChange={onChange}
            color="red"
            variant="light"
            icon={<IconAlarm size={14} />}
            aria-label={t("index.showOverdue")}
            style={{ flexShrink: 0 }}
        >
            {t("index.overdue", { count })}
        </Chip>
    );
}

type WorkflowSort = components["schemas"]["WorkflowSort"];

/** Orders a workflow list: newest first, or by the soonest deadline still to be met. */
export function WorkflowSortSelect({
    value,
    onChange,
}: {
    value: WorkflowSort;
    onChange: (sort: WorkflowSort) => void;
}) {
    const { t } = useTranslation("workflows");

    return (
        <Select
            data={[
                { value: "newest", label: t("index.sortNewest") },
                { value: "deadline", label: t("index.sortDeadline") },
            ]}
            value={value}
            onChange={(sort) => sort && onChange(sort as WorkflowSort)}
            allowDeselect={false}
            leftSection={<IconArrowsSort size={16} />}
            w={{ base: "100%", sm: 220 }}
            aria-label={t("index.sortBy")}
        />
    );
}

// The filter tabs, in the order a workflow moves through them.
const STATUS_FILTERS: WorkflowStatus[] = [
    "draft",
    "pending",
    "recall_pending",
    "approved",
    "rejected",
    "recalled",
    "cancelled",
];

/** Narrows a workflow list to one status: "all", then each status that has workflows or is chosen. */
export function WorkflowStatusFilter({
    counts,
    value,
    allLabel,
    onChange,
}: {
    counts: Record<WorkflowStatus, number>;
    value: WorkflowStatus | null | undefined;
    allLabel: string;
    onChange: (status: WorkflowStatus | null) => void;
}) {
    const options = [
        { value: "all", label: allLabel },
        ...STATUS_FILTERS.filter((status) => counts[status] > 0 || status === value).map(
            (status) => ({
                value: status,
                label: `${WORKFLOW_STATUSES[status].label} · ${counts[status]}`,
            }),
        ),
    ];

    return (
        <ScrollArea type="never" style={{ minWidth: 0 }}>
            <SegmentedControl
                value={value ?? "all"}
                onChange={(status) =>
                    onChange(status === "all" ? null : (status as WorkflowStatus))
                }
                data={options}
            />
        </ScrollArea>
    );
}

/**
 * The workflow's name, linking to its approvals, over its document's file name: with a file icon
 * (`withIcon`, tables) or as two plain lines inside the caller's box (cards).
 */
export function WorkflowName({
    workflow,
    lineClamp = 1,
    withIcon = true,
}: {
    workflow: { id: string; name: string; document: { original_filename: string } };
    lineClamp?: number;
    withIcon?: boolean;
}) {
    const name = (
        <Anchor
            component={Link}
            href={url.GET("/workflows/{document_workflow}/approvals", {
                params: { path: { document_workflow: workflow.id } },
            })}
            size="sm"
            fw={500}
            lineClamp={lineClamp}
            c="inherit"
        >
            {workflow.name}
        </Anchor>
    );
    const filename = (
        <Text size="xs" c="dimmed" lineClamp={1}>
            {workflow.document.original_filename}
        </Text>
    );

    if (!withIcon) {
        return (
            <>
                {name}
                {filename}
            </>
        );
    }

    return (
        <Stack gap={2}>
            {name}
            <Group gap={4} wrap="nowrap">
                <IconFileText size={14} stroke={1.5} color="gray" />
                {filename}
            </Group>
        </Stack>
    );
}
