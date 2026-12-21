import { Link } from "@inertiajs/react";
import {
    Alert,
    Anchor,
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
    IconCircleCheck,
    IconClockHour4,
    IconFileText,
    IconHistory,
    IconInbox,
    IconSignature,
    IconUpload,
} from "@tabler/icons-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import DeadlineCalendar, { DeadlineAgenda } from "@/components/DeadlineCalendar";
import PageHeader from "@/components/PageHeader";
import { DeadlineBadge, WorkflowStatusBadge } from "@/components/WorkflowBadges";
import i18n from "@/i18n";
import { UPLOAD_HASH } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["DashboardPageProps"];
type Stats = PageProps["stats"];
type SignatureRequest = PageProps["waiting"][number];
type Workflow = PageProps["in_progress"][number];

/** The counts beside what needs the user: each a link to the workflows it counts. */
const STATS: { key: Exclude<keyof Stats, "waiting_for_you">; label: string; href: string }[] = [
    {
        key: "in_progress",
        label: i18n.t("overview:overview.workflowsInProgress"),
        href: url.GET("/workflows", { params: { query: { status: "pending" } } }),
    },
    {
        key: "drafts",
        label: i18n.t("overview:overview.drafts"),
        href: url.GET("/workflows", { params: { query: { status: "draft" } } }),
    },
    {
        key: "approved_this_month",
        label: i18n.t("overview:overview.approvedThisMonth"),
        href: url.GET("/workflows", { params: { query: { status: "approved" } } }),
    },
];

function StatLine({ stats }: { stats: Stats }) {
    return (
        <Group gap="xl" style={{ rowGap: 4 }}>
            {STATS.map((stat) => (
                <Anchor
                    key={stat.key}
                    component={Link}
                    href={stat.href}
                    c="inherit"
                    underline="hover"
                >
                    <Group gap={6} wrap="nowrap" align="baseline">
                        <Text span fz="lg" fw={600}>
                            {stats[stat.key].toLocaleString()}
                        </Text>
                        <Text span size="sm" c="dimmed">
                            {stat.label}
                        </Text>
                    </Group>
                </Anchor>
            ))}
        </Group>
    );
}

/** A titled part of the page: in a panel, or `plain` on the page itself, for what's secondary. */
function Section({
    title,
    action,
    plain = false,
    children,
}: {
    title: string;
    action?: ReactNode;
    plain?: boolean;
    children: ReactNode;
}) {
    const body = (
        <>
            <Group justify="space-between" mb="sm">
                <Title order={plain ? 5 : 4}>{title}</Title>
                {action}
            </Group>
            {children}
        </>
    );

    return plain ? (
        <Box>{body}</Box>
    ) : (
        <Paper withBorder radius="sm" p="md">
            {body}
        </Paper>
    );
}

function Empty({ children }: { children: ReactNode }) {
    return (
        <Stack align="center" gap={4} py="md">
            <IconInbox size={24} stroke={1.5} color="gray" />
            <Text size="sm" c="dimmed" ta="center">
                {children}
            </Text>
        </Stack>
    );
}

function WaitingRow({ request }: { request: SignatureRequest }) {
    const { t } = useTranslation("overview");

    return (
        <Group justify="space-between" gap="sm">
            <Box style={{ minWidth: 0, flex: "1 1 240px" }}>
                <Text size="sm" fw={500} lineClamp={2}>
                    {request.document.original_filename}
                </Text>
                <Text size="xs" c="dimmed" lineClamp={1}>
                    {t("overview.fromRequested", {
                        workflow: request.workflow.name,
                        requester: request.requested_by.name,
                        requestedAt: formatDate(request.requested_at),
                    })}
                </Text>
            </Box>
            <Button
                component={Link}
                href={url.GET("/workflows/{document_workflow}/review", {
                    params: { path: { document_workflow: request.workflow.id } },
                })}
                size="sm"
                style={{ flexShrink: 0 }}
            >
                {t("overview.reviewAndSign")}
            </Button>
        </Group>
    );
}

function InProgressRow({ workflow }: { workflow: Workflow }) {
    const { t } = useTranslation("overview");

    const { signatory_count: signatories, approved_count: approved } = workflow;

    return (
        <Stack gap={6}>
            <Group justify="space-between" wrap="nowrap" gap="sm">
                <Box style={{ minWidth: 0 }}>
                    <Anchor
                        component={Link}
                        href={url.GET("/workflows/{document_workflow}/approvals", {
                            params: { path: { document_workflow: workflow.id } },
                        })}
                        size="sm"
                        fw={500}
                        c="inherit"
                        lineClamp={1}
                    >
                        {workflow.name}
                    </Anchor>
                    <Text size="xs" c="dimmed" lineClamp={1}>
                        {workflow.document.original_filename}
                    </Text>
                    {/* Separate elements, not one string: a name in another script ran into the
                        count beside it. */}
                    {workflow.current_level !== null && workflow.current_level !== undefined && (
                        <Group gap={6} wrap="nowrap">
                            <Text size="xs" style={{ whiteSpace: "nowrap" }}>
                                {t("overview.levelOf", {
                                    currentLevel: workflow.current_level,
                                    levelCount: workflow.level_count,
                                })}
                            </Text>
                            {workflow.current_level_name && (
                                <Text size="xs" c="dimmed" lineClamp={1}>
                                    {workflow.current_level_name}
                                </Text>
                            )}
                        </Group>
                    )}
                </Box>
                <Stack gap={4} align="flex-end" style={{ flexShrink: 0 }}>
                    <WorkflowStatusBadge status={workflow.status} />
                    <DeadlineBadge deadlineAt={workflow.deadline_at} />
                </Stack>
            </Group>
            <Group gap="xs" wrap="nowrap">
                <Progress
                    value={signatories ? (approved / signatories) * 100 : 0}
                    size="sm"
                    radius="xl"
                    style={{ flex: 1 }}
                    aria-label={t("overview.ofSigned", { approved, signatories })}
                />
                <Text size="xs" c="dimmed" style={{ whiteSpace: "nowrap" }}>
                    {t("overview.signed", { approved, signatories })}
                </Text>
            </Group>
        </Stack>
    );
}

/**
 * What the page is for: the documents waiting for the user's signature, first and in green; or,
 * when there are none, one quiet line saying so.
 */
function WaitingForYou({ waiting, count }: { waiting: SignatureRequest[]; count: number }) {
    const { t } = useTranslation("overview");

    if (waiting.length === 0) {
        return (
            <Group gap="xs" wrap="nowrap">
                <IconCircleCheck
                    size={18}
                    stroke={1.5}
                    color="var(--mantine-color-forest-filled)"
                />
                <Text size="sm" c="dimmed">
                    {t("overview.nothingIsWaitingFor")}
                </Text>
            </Group>
        );
    }

    return (
        <Paper
            radius="md"
            p="lg"
            style={{
                background: "var(--mantine-color-forest-light)",
                border: "1px solid var(--mantine-color-forest-light-hover)",
            }}
        >
            <Group justify="space-between" mb="md">
                <Group gap="xs">
                    <IconSignature size={20} stroke={1.5} />
                    <Title order={3}>{t("overview.waitingForYourSignature")}</Title>
                </Group>
                {count > waiting.length && (
                    <Anchor component={Link} href={url.GET("/signatures")} size="sm">
                        {t("overview.seeAll", { waitingForYou: count })}
                    </Anchor>
                )}
            </Group>
            <Stack gap="md">
                {waiting.map((request) => (
                    <WaitingRow key={request.participant_id} request={request} />
                ))}
            </Stack>
        </Paper>
    );
}

/** The next deadlines as a list, with the whole month a click away. */
function Deadlines() {
    const { t } = useTranslation("overview");
    const [month, setMonth] = useState(false);

    return (
        <Section
            title={t("overview.comingUp")}
            action={
                <Button variant="subtle" size="compact-sm" onClick={() => setMonth(!month)}>
                    {month ? t("overview.showList") : t("overview.showMonth")}
                </Button>
            }
        >
            <Text size="xs" c="dimmed" mb="sm">
                {t("overview.deadlinesExplained")}
            </Text>
            {month ? <DeadlineCalendar /> : <DeadlineAgenda />}
        </Section>
    );
}

export default function Overview(props: PageProps) {
    const { t } = useTranslation("overview");

    const {
        stats,
        waiting,
        in_progress: inProgress,
        activity,
        recent_documents: documents,
    } = props;

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("overview.title")}
                description={t("overview.whatNeedsYourAttention")}
                actions={
                    <Button
                        component={Link}
                        href={`${url.GET("/documents")}${UPLOAD_HASH}`}
                        variant="default"
                        size="sm"
                        leftSection={<IconUpload size={16} stroke={1.5} />}
                    >
                        {t("overview.uploadADocument")}
                    </Button>
                }
            />

            <WaitingForYou waiting={waiting} count={stats.waiting_for_you} />

            <StatLine stats={stats} />

            {!props.saved_signature && (
                <Alert color="orange" variant="light" icon={<IconSignature size={18} />}>
                    <Group justify="space-between" gap="sm">
                        <Text size="sm">{t("overview.noSignatureYet")}</Text>
                        <Button
                            component={Link}
                            href={url.GET("/signatures")}
                            size="xs"
                            leftSection={<IconSignature size={14} />}
                        >
                            {t("overview.saveSignature")}
                        </Button>
                    </Group>
                </Alert>
            )}

            <Grid gap="xl">
                <Grid.Col span={{ base: 12, md: 8 }}>
                    <Stack gap="lg">
                        <Section
                            title={t("overview.yourWorkflowsInProgress")}
                            action={
                                stats.in_progress > inProgress.length && (
                                    <Anchor
                                        component={Link}
                                        href={url.GET("/workflows", {
                                            params: { query: { status: "pending" } },
                                        })}
                                        size="sm"
                                    >
                                        {t("overview.seeAll2", { inProgress: stats.in_progress })}
                                    </Anchor>
                                )
                            }
                        >
                            {inProgress.length === 0 ? (
                                <Empty>{t("overview.workflowsYouStartWill")}</Empty>
                            ) : (
                                <Stack gap="md">
                                    {inProgress.map((workflow) => (
                                        <InProgressRow key={workflow.id} workflow={workflow} />
                                    ))}
                                </Stack>
                            )}
                        </Section>

                        {props.has_deadlines && <Deadlines />}
                    </Stack>
                </Grid.Col>

                <Grid.Col span={{ base: 12, md: 4 }}>
                    <Stack gap="xl">
                        <Section plain title={t("overview.recentActivity")}>
                            {activity.length === 0 ? (
                                <Empty>{t("overview.activityOnYourWorkflows")}</Empty>
                            ) : (
                                <Timeline bulletSize={20} lineWidth={2}>
                                    {activity.map((entry) => (
                                        <Timeline.Item
                                            key={entry.id}
                                            bullet={<IconHistory size={12} />}
                                        >
                                            <Text size="sm" fw={500}>
                                                {entry.title}
                                            </Text>
                                            <Anchor
                                                component={Link}
                                                href={url.GET(
                                                    "/workflows/{document_workflow}/approvals",
                                                    {
                                                        params: {
                                                            path: {
                                                                document_workflow:
                                                                    entry.workflow_id,
                                                            },
                                                        },
                                                    },
                                                )}
                                                size="xs"
                                                lineClamp={1}
                                            >
                                                {entry.workflow_name}
                                            </Anchor>
                                            {entry.impersonator_name && (
                                                <Text size="xs" c="orange">
                                                    {t("overview.doneByImpersonating", {
                                                        impersonatorName: entry.impersonator_name,
                                                    })}
                                                </Text>
                                            )}
                                            <Text size="xs" c="dimmed">
                                                {formatDate(entry.created_at)}
                                            </Text>
                                        </Timeline.Item>
                                    ))}
                                </Timeline>
                            )}
                        </Section>

                        <Section
                            plain
                            title={t("overview.recentUploads")}
                            action={
                                <Anchor component={Link} href={url.GET("/documents")} size="sm">
                                    {t("overview.allDocuments")}
                                </Anchor>
                            }
                        >
                            {documents.length === 0 ? (
                                <Empty>{t("overview.documentsYouUploadWill")}</Empty>
                            ) : (
                                <Stack gap="sm">
                                    {documents.map((document) => (
                                        <Group key={document.id} gap="sm" wrap="nowrap">
                                            <IconFileText
                                                size={18}
                                                stroke={1.5}
                                                color="gray"
                                                style={{ flexShrink: 0 }}
                                            />
                                            <Box style={{ minWidth: 0, flex: 1 }}>
                                                <Text size="sm" lineClamp={1}>
                                                    {document.original_filename}
                                                </Text>
                                                <Text size="xs" c="dimmed">
                                                    {formatDate(document.uploaded_at)}
                                                </Text>
                                            </Box>
                                            {!document.uploaded && (
                                                <Badge
                                                    size="xs"
                                                    variant="light"
                                                    color="yellow"
                                                    leftSection={<IconClockHour4 size={10} />}
                                                >
                                                    {t("overview.uploading")}
                                                </Badge>
                                            )}
                                        </Group>
                                    ))}
                                </Stack>
                            )}
                        </Section>
                    </Stack>
                </Grid.Col>
            </Grid>
        </Stack>
    );
}
