import { Link, router } from "@inertiajs/react";
import {
    Anchor,
    Box,
    Button,
    Code,
    Divider,
    Grid,
    Group,
    Paper,
    Progress,
    Stack,
    Text,
    Title,
    Tooltip,
} from "@mantine/core";
import {
    IconArrowLeft,
    IconDownload,
    IconFileCertificate,
    IconFileText,
    IconHistory,
    IconPencilCheck,
    IconRefresh,
} from "@tabler/icons-react";
import { type ReactNode, useEffect, useState } from "react";
import ApprovalTimeline from "@/components/ApprovalTimeline";
import DocumentId from "@/components/DocumentId";
import PageHeader from "@/components/PageHeader";
import { WorkflowStatusBadge, WorkflowTypeBadge } from "@/components/WorkflowBadges";
import { CancelButton, CancellationNotice } from "@/components/WorkflowCancellation";
import WorkflowChanges from "@/components/WorkflowChanges";
import { RecallButton, RecallNotice } from "@/components/WorkflowRecall";
import { AddSignatoryModal, RemoveSignatoryModal } from "@/components/WorkflowSignatoryChanges";
import { downloadDocument, downloadSignedDocument } from "@/lib/documents";
import { formatBytes, formatDate } from "@/lib/format";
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
                                {entry.details.map((detail) => (
                                    <Text key={detail} size="xs" c="dimmed">
                                        {detail}
                                    </Text>
                                ))}
                                <Text size="xs" c="dimmed">
                                    {formatDate(entry.created_at)}
                                    {entry.ip_address && (
                                        <>
                                            {" · from "}
                                            <Tooltip
                                                label={entry.user_agent ?? "Browser unknown"}
                                                multiline
                                                maw={360}
                                            >
                                                <Text span size="xs" td="underline dotted">
                                                    {entry.ip_address}
                                                </Text>
                                            </Tooltip>
                                        </>
                                    )}
                                </Text>
                            </Box>
                        ))}
                    </Stack>
                )}
            </Stack>
        </Paper>
    );
}

function DocumentRow({
    icon,
    label,
    name,
    id,
    details,
    sha256,
    action,
}: {
    icon: ReactNode;
    label: string;
    name: string;
    id?: string;
    details: string;
    sha256?: string | null;
    action?: ReactNode;
}) {
    return (
        <Group justify="space-between" align="flex-start" wrap="nowrap">
            <Group gap="sm" align="flex-start" wrap="nowrap" style={{ minWidth: 0 }}>
                {icon}
                <Stack gap={2} style={{ minWidth: 0 }}>
                    <Text size="xs" c="dimmed" tt="uppercase" fw={600}>
                        {label}
                    </Text>
                    <Text size="sm" fw={500} lineClamp={1}>
                        {name}
                    </Text>
                    {id && <DocumentId id={id} />}
                    <Text size="xs" c="dimmed">
                        {details}
                    </Text>
                    {sha256 && (
                        <Tooltip label="SHA-256" openDelay={300}>
                            <Code style={{ wordBreak: "break-all" }}>{sha256}</Code>
                        </Tooltip>
                    )}
                </Stack>
            </Group>
            {action}
        </Group>
    );
}

type Workflow = PageProps["workflow"];

// Module state rather than React state: Inertia remounts the page after an action, and a manual
// refresh should forget it.
const lastStatus = new Map<string, Workflow["status"]>();
const preparing = new Set<string>();

/**
 * Whether the signed copy is probably still being made: for the seconds the server says are
 * left after approval (counted from when they arrived, so this computer's clock doesn't matter),
 * and for as long as it takes when this page saw it approved. Making it, or giving up on it, sends a live
 * update that ends this.
 */
function useSignedCopyBeingMade(workflow: Workflow) {
    const previous = lastStatus.get(workflow.id);
    lastStatus.set(workflow.id, workflow.status);

    if (previous && previous !== "approved" && workflow.status === "approved") {
        preparing.add(workflow.id);
    }
    if (workflow.signed_document || workflow.signing_failed_at) {
        preparing.delete(workflow.id);
    }

    const seconds = workflow.retry_signing_in ?? 0;
    const [waitingFor, setWaitingFor] = useState(seconds);
    useEffect(() => {
        setWaitingFor(seconds);
        if (seconds <= 0) return;

        const timer = setTimeout(() => setWaitingFor(0), seconds * 1000);
        return () => clearTimeout(timer);
    }, [seconds]);

    return preparing.has(workflow.id) || waitingFor > 0;
}

function RetrySigningButton({ workflowId, waiting }: { workflowId: string; waiting: boolean }) {
    const [retrying, setRetrying] = useState(false);

    const button = (
        <Button
            size="xs"
            variant="light"
            leftSection={<IconRefresh size={14} />}
            loading={retrying}
            disabled={waiting}
            onClick={() =>
                router.post(
                    `/workflows/${workflowId}/signed-document`,
                    {},
                    {
                        preserveScroll: true,
                        onStart: () => setRetrying(true),
                        onFinish: () => setRetrying(false),
                    },
                )
            }
        >
            Retry
        </Button>
    );

    return waiting ? (
        <Tooltip label="It's being made now. If it can't be, you can retry once it says so.">
            <span>{button}</span>
        </Tooltip>
    ) : (
        button
    );
}

/** Once approved: the original the signatories approved, and the copy with their signatures. */
function ApprovedDocuments({ workflow }: Pick<PageProps, "workflow">) {
    const beingMade = useSignedCopyBeingMade(workflow);
    if (workflow.status !== "approved") return null;

    const original = workflow.document;
    const signed = workflow.signed_document;
    const failedAt = signed ? null : workflow.signing_failed_at;

    return (
        <Paper withBorder radius="sm" p="md">
            <Stack gap="md">
                <DocumentRow
                    icon={<IconFileCertificate size={28} stroke={1.5} color="teal" />}
                    label="Signed copy"
                    name={signed?.original_filename ?? (failedAt ? "Not made" : "Being prepared")}
                    id={signed?.id}
                    details={
                        signed
                            ? `Signatures stamped in, audit trail appended · ${formatBytes(signed.size_bytes)} · ${formatDate(signed.created_at)}`
                            : failedAt
                              ? `It couldn't be made (${formatDate(failedAt)}). Retry, or ask an administrator if it keeps failing.`
                              : "It's usually ready within a minute. If it doesn't appear, retry."
                    }
                    sha256={signed?.sha256}
                    action={
                        signed
                            ? workflow.can.download && (
                                  <Button
                                      size="xs"
                                      color="teal"
                                      leftSection={<IconDownload size={14} />}
                                      onClick={() => downloadSignedDocument(workflow.id)}
                                  >
                                      Download signed PDF
                                  </Button>
                              )
                            : workflow.can.retry_signing && (
                                  <RetrySigningButton
                                      workflowId={workflow.id}
                                      waiting={beingMade}
                                  />
                              )
                    }
                />
                <Divider />
                <DocumentRow
                    icon={<IconFileText size={28} stroke={1.5} color="gray" />}
                    label="Original"
                    name={original.original_filename}
                    id={original.id}
                    details={`As uploaded, unchanged · ${formatBytes(original.size_bytes)} · ${formatDate(original.uploaded_at)}`}
                    sha256={original.sha256}
                    action={
                        workflow.can.download && (
                            <Button
                                size="xs"
                                variant="default"
                                leftSection={<IconDownload size={14} />}
                                onClick={() => downloadDocument(original.id)}
                            >
                                Download original
                            </Button>
                        )
                    }
                />
            </Stack>
        </Paper>
    );
}

export default function WorkflowApprovals({ workflow, levels, history }: PageProps) {
    type Level = PageProps["levels"][number];
    type Approver = Level["approvers"][number];
    const signing = levels.flatMap((level) => level.approvers.map((approver) => approver.user_id));
    const [removing, setRemoving] = useState<{ approver: Approver; level: Level } | null>(null);
    const [adding, setAdding] = useState<Level | null>(null);
    const changing = workflow.can.change_signatories;

    return (
        <Stack gap="lg">
            <WorkflowChanges onChange={(id) => id === workflow.id && router.reload()} />
            <Anchor component={Link} href="/workflows" size="sm" c="dimmed">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    Workflows
                </Group>
            </Anchor>

            <PageHeader
                title={workflow.name}
                meta={<DocumentId id={workflow.id} label="workflow ID" icon />}
                description={`Created by ${workflow.created_by.name} on ${formatDate(workflow.created_at)}`}
                actions={
                    <Group gap="xs">
                        {workflow.can.update && (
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
                        )}
                        {workflow.can.place_new_boxes && (
                            <Button
                                size="xs"
                                variant="light"
                                color="orange"
                                leftSection={<IconPencilCheck size={14} />}
                                onClick={() =>
                                    router.visit(`/workflows/${workflow.id}/signature-placement`)
                                }
                            >
                                Place new signatories' boxes
                            </Button>
                        )}
                        {workflow.can.recall && <RecallButton workflow={workflow} />}
                        {workflow.can.cancel && <CancelButton workflow={workflow} />}
                    </Group>
                }
            />

            <Group gap="xs">
                <WorkflowStatusBadge status={workflow.status} />
                <WorkflowTypeBadge type={workflow.type} />
                <Group gap={4} wrap="nowrap" align="flex-start">
                    <IconFileText size={14} stroke={1.5} color="gray" style={{ marginTop: 3 }} />
                    <Box style={{ minWidth: 0 }}>
                        <Text size="sm" c="dimmed" lineClamp={1}>
                            {workflow.document.original_filename}
                        </Text>
                        {/* Once approved, the documents section below shows it. */}
                        {workflow.status !== "approved" && <DocumentId id={workflow.document.id} />}
                    </Box>
                </Group>
            </Group>

            <RecallNotice workflow={workflow} />
            <CancellationNotice workflow={workflow} />

            <ApprovedDocuments workflow={workflow} />

            <Grid gap="lg">
                <Grid.Col span={{ base: 12, md: 8 }}>
                    <Stack gap="lg">
                        <Summary workflow={workflow} levels={levels} />

                        <ApprovalTimeline
                            levels={levels}
                            onRemove={
                                changing
                                    ? (approver, level) => setRemoving({ approver, level })
                                    : undefined
                            }
                            onAdd={changing ? setAdding : undefined}
                        />
                    </Stack>
                </Grid.Col>

                <Grid.Col span={{ base: 12, md: 4 }}>
                    <History history={history} />
                </Grid.Col>
            </Grid>

            <RemoveSignatoryModal
                workflowId={workflow.id}
                removing={removing}
                signing={signing}
                onClose={() => setRemoving(null)}
            />
            <AddSignatoryModal
                workflowId={workflow.id}
                level={adding}
                signing={signing}
                onClose={() => setAdding(null)}
            />
        </Stack>
    );
}
