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
    SimpleGrid,
    Stack,
    Text,
    Timeline,
    Title,
    UnstyledButton,
} from "@mantine/core";
import {
    IconCircleCheck,
    IconClockHour4,
    IconFilePencil,
    IconFileText,
    IconHistory,
    IconInbox,
    IconSignature,
    IconUpload,
} from "@tabler/icons-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import DeadlineCalendar from "@/components/DeadlineCalendar";
import DocumentId from "@/components/DocumentId";
import PageHeader from "@/components/PageHeader";
import { DeadlineBadge, WorkflowStatusBadge } from "@/components/WorkflowBadges";
import i18n from "@/i18n";
import { UPLOAD_HASH } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import { describeActivity } from "@/lib/workflows";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["DashboardPageProps"];
type Stats = PageProps["stats"];
type SignatureRequest = PageProps["waiting"][number];
type Workflow = PageProps["in_progress"][number];

const STATS: {
    key: keyof Stats;
    label: string;
    href: string;
    icon: typeof IconSignature;
}[] = [
    {
        key: "waiting_for_you",
        label: i18n.t("overview:overview.waitingForYourSignature"),
        href: url.GET("/signatures"),
        icon: IconSignature,
    },
    {
        key: "in_progress",
        label: i18n.t("overview:overview.workflowsInProgress"),
        href: url.GET("/workflows", { params: { query: { status: "pending" } } }),
        icon: IconClockHour4,
    },
    {
        key: "drafts",
        label: i18n.t("overview:overview.drafts"),
        href: url.GET("/workflows", { params: { query: { status: "draft" } } }),
        icon: IconFilePencil,
    },
    {
        key: "approved_this_month",
        label: i18n.t("overview:overview.approvedThisMonth"),
        href: url.GET("/workflows", { params: { query: { status: "approved" } } }),
        icon: IconCircleCheck,
    },
];

function StatTile({
    stat: { label, href, icon: Icon },
    value,
}: {
    stat: (typeof STATS)[number];
    value: number;
}) {
    return (
        <UnstyledButton component={Link} href={href}>
            <Paper withBorder radius="sm" p="md" h="100%">
                <Group justify="space-between" align="flex-start" wrap="nowrap">
                    <Text size="sm" c="dimmed">
                        {label}
                    </Text>
                    <Icon size={18} stroke={1.5} color="var(--mantine-color-dimmed)" />
                </Group>
                <Text fz={28} fw={600} mt={4}>
                    {value.toLocaleString()}
                </Text>
            </Paper>
        </UnstyledButton>
    );
}

function Section({
    title,
    action,
    children,
}: {
    title: string;
    action?: ReactNode;
    children: ReactNode;
}) {
    return (
        <Paper withBorder radius="sm" p="md">
            <Group justify="space-between" mb="sm">
                <Title order={4}>{title}</Title>
                {action}
            </Group>
            {children}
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
        <Group justify="space-between" wrap="nowrap" gap="sm">
            <Box style={{ minWidth: 0 }}>
                <Text size="sm" fw={500} lineClamp={1}>
                    {request.document.original_filename}
                </Text>
                <DocumentId id={request.document.id} />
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
                size="xs"
                variant="light"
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
                        {workflow.current_level !== null && workflow.current_level !== undefined
                            ? t("overview.levelOf", {
                                  currentLevel: workflow.current_level,
                                  levelCount: workflow.level_count,
                              })
                            : ""}
                        {workflow.current_level_name ? ` · ${workflow.current_level_name}` : ""}
                    </Text>
                    <DocumentId id={workflow.document.id} />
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

            <SimpleGrid cols={{ base: 2, md: 4 }} spacing="md">
                {STATS.map((stat) => (
                    <StatTile key={stat.key} stat={stat} value={stats[stat.key]} />
                ))}
            </SimpleGrid>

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

            <Grid gap="lg">
                <Grid.Col span={{ base: 12, md: 8 }}>
                    <Stack gap="lg">
                        <Section
                            title={t("overview.waitingForYourSignature")}
                            action={
                                stats.waiting_for_you > waiting.length && (
                                    <Anchor
                                        component={Link}
                                        href={url.GET("/signatures")}
                                        size="sm"
                                    >
                                        {t("overview.seeAll", {
                                            waitingForYou: stats.waiting_for_you,
                                        })}
                                    </Anchor>
                                )
                            }
                        >
                            {waiting.length === 0 ? (
                                <Empty>{t("overview.nothingIsWaitingFor")}</Empty>
                            ) : (
                                <Stack gap="md">
                                    {waiting.map((request) => (
                                        <WaitingRow
                                            key={request.participant_id}
                                            request={request}
                                        />
                                    ))}
                                </Stack>
                            )}
                        </Section>

                        {props.has_deadlines && (
                            <Section title={t("overview.signatureDeadlines")}>
                                <Text size="xs" c="dimmed" mb="sm">
                                    {t("overview.deadlinesExplained")}
                                </Text>
                                <DeadlineCalendar />
                            </Section>
                        )}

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
                    </Stack>
                </Grid.Col>

                <Grid.Col span={{ base: 12, md: 4 }}>
                    <Stack gap="lg">
                        <Section title={t("overview.recentActivity")}>
                            {activity.length === 0 ? (
                                <Empty>{t("overview.activityOnYourWorkflows")}</Empty>
                            ) : (
                                <Timeline bulletSize={20} lineWidth={2}>
                                    {activity.map((entry) => (
                                        <Timeline.Item
                                            key={entry.id}
                                            bullet={<IconHistory size={12} />}
                                        >
                                            <Text size="sm">
                                                <Text span fw={500} inherit>
                                                    {entry.actor_name ?? "Paperless"}
                                                </Text>{" "}
                                                {describeActivity(entry.action)}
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
                                                <DocumentId id={document.id} />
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
