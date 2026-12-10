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
import DocumentId from "@/components/DocumentId";
import PageHeader from "@/components/PageHeader";
import { WorkflowStatusBadge } from "@/components/WorkflowBadges";
import { UPLOAD_HASH } from "@/lib/documents";
import { formatDate } from "@/lib/format";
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
        label: "Waiting for your signature",
        href: "/signatures",
        icon: IconSignature,
    },
    {
        key: "in_progress",
        label: "Workflows in progress",
        href: "/workflows?status=pending",
        icon: IconClockHour4,
    },
    { key: "drafts", label: "Drafts", href: "/workflows?status=draft", icon: IconFilePencil },
    {
        key: "approved_this_month",
        label: "Approved this month",
        href: "/workflows?status=approved",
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
    return (
        <Group justify="space-between" wrap="nowrap" gap="sm">
            <Box style={{ minWidth: 0 }}>
                <Text size="sm" fw={500} lineClamp={1}>
                    {request.document.original_filename}
                </Text>
                <DocumentId id={request.document.id} />
                <Text size="xs" c="dimmed" lineClamp={1}>
                    {request.workflow.name} · from {request.requested_by.name} · requested{" "}
                    {formatDate(request.requested_at)}
                </Text>
            </Box>
            <Button
                component={Link}
                href={`/workflows/${request.workflow.id}/review`}
                size="xs"
                variant="light"
                style={{ flexShrink: 0 }}
            >
                Review and sign
            </Button>
        </Group>
    );
}

function InProgressRow({ workflow }: { workflow: Workflow }) {
    const { signatory_count: signatories, approved_count: approved } = workflow;

    return (
        <Stack gap={6}>
            <Group justify="space-between" wrap="nowrap" gap="sm">
                <Box style={{ minWidth: 0 }}>
                    <Anchor
                        component={Link}
                        href={`/workflows/${workflow.id}/approvals`}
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
                            ? ` · level ${workflow.current_level} of ${workflow.level_count}`
                            : ""}
                        {workflow.current_level_name ? ` · ${workflow.current_level_name}` : ""}
                    </Text>
                    <DocumentId id={workflow.document.id} />
                </Box>
                <WorkflowStatusBadge status={workflow.status} />
            </Group>
            <Group gap="xs" wrap="nowrap">
                <Progress
                    value={signatories ? (approved / signatories) * 100 : 0}
                    size="sm"
                    radius="xl"
                    style={{ flex: 1 }}
                    aria-label={`${approved} of ${signatories} signed`}
                />
                <Text size="xs" c="dimmed" style={{ whiteSpace: "nowrap" }}>
                    {approved}/{signatories} signed
                </Text>
            </Group>
        </Stack>
    );
}

export default function Overview(props: PageProps) {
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
                title={props.title}
                description="What needs your attention across documents and workflows."
                actions={
                    <Button
                        component={Link}
                        href={`/documents${UPLOAD_HASH}`}
                        variant="default"
                        size="sm"
                        leftSection={<IconUpload size={16} stroke={1.5} />}
                    >
                        Upload a document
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
                    <Text size="sm">
                        You haven't saved a signature yet, so you can't sign documents.{" "}
                        <Anchor component={Link} href="/signatures" size="sm">
                            Save one now
                        </Anchor>
                    </Text>
                </Alert>
            )}

            <Grid gap="lg">
                <Grid.Col span={{ base: 12, md: 8 }}>
                    <Stack gap="lg">
                        <Section
                            title="Waiting for your signature"
                            action={
                                stats.waiting_for_you > waiting.length && (
                                    <Anchor component={Link} href="/signatures" size="sm">
                                        See all {stats.waiting_for_you}
                                    </Anchor>
                                )
                            }
                        >
                            {waiting.length === 0 ? (
                                <Empty>Nothing is waiting for your signature.</Empty>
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

                        <Section
                            title="Your workflows in progress"
                            action={
                                stats.in_progress > inProgress.length && (
                                    <Anchor
                                        component={Link}
                                        href="/workflows?status=pending"
                                        size="sm"
                                    >
                                        See all {stats.in_progress}
                                    </Anchor>
                                )
                            }
                        >
                            {inProgress.length === 0 ? (
                                <Empty>Workflows you start will show their progress here.</Empty>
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
                        <Section title="Recent activity">
                            {activity.length === 0 ? (
                                <Empty>Activity on your workflows will appear here.</Empty>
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
                                                href={`/workflows/${entry.workflow_id}/approvals`}
                                                size="xs"
                                                lineClamp={1}
                                            >
                                                {entry.workflow_name}
                                            </Anchor>
                                            {entry.impersonator_name && (
                                                <Text size="xs" c="orange">
                                                    Done by {entry.impersonator_name}, impersonating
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
                            title="Recent uploads"
                            action={
                                <Anchor component={Link} href="/documents" size="sm">
                                    All documents
                                </Anchor>
                            }
                        >
                            {documents.length === 0 ? (
                                <Empty>Documents you upload will appear here.</Empty>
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
                                                    Uploading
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
