import { Link, router } from "@inertiajs/react";
import {
    Anchor,
    Box,
    Button,
    Code,
    Divider,
    EmptyState,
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
import { Trans, useTranslation } from "react-i18next";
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
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["WorkflowApprovalsPageProps"];

/** An address, with the browser it came from on hover. */
function IpAddress({ ip, browser }: { ip: string; browser: string }) {
    return (
        <Tooltip label={browser} multiline maw={360}>
            <Text span size="xs" td="underline dotted">
                {ip}
            </Text>
        </Tooltip>
    );
}

/** "Aisha, Ben and Chen", in the page's language where the browser knows how; else with commas. */
function listOf(names: string[], language: string, separator: string) {
    return Intl.ListFormat.supportedLocalesOf([language]).length > 0
        ? new Intl.ListFormat(language, { type: "conjunction" }).format(names)
        : names.join(separator);
}

/** How far the workflow has got, and who it's waiting for. */
function Summary({ workflow, levels }: Pick<PageProps, "workflow" | "levels">) {
    const { t, i18n } = useTranslation("workflows");

    const approvers = levels.flatMap((level) => level.approvers);
    const approved = approvers.filter((approver) => approver.status === "approved").length;
    const waitingOn = approvers
        .filter((approver) => approver.waiting)
        .map((approver) => approver.name);
    const levelCount = levels.length;

    const where =
        workflow.status === "draft"
            ? t("approvals.notStartedYet")
            : workflow.current_level
              ? t("approvals.levelOf", { currentLevel: workflow.current_level, levelCount })
              : workflow.completed_at
                ? t("approvals.finished", { completedAt: formatDate(workflow.completed_at) })
                : "—";

    return (
        <Paper withBorder radius="sm" p="md">
            <Stack gap="xs">
                <Group justify="space-between">
                    <Text size="sm" fw={500}>
                        {t("approvals.ofApproved", { approved, length: approvers.length })}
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
                {workflow.status === "pending" && waitingOn.length > 0 && (
                    <Text size="sm">
                        {t("approvals.waitingOn", {
                            names: listOf(
                                waitingOn,
                                i18n.language,
                                t("approvals.languageSeparator"),
                            ),
                        })}
                    </Text>
                )}
            </Stack>
        </Paper>
    );
}

/** What the workflow saved from the organization's settings when it was created, as a footnote. */
function Settings({ workflow }: Pick<PageProps, "workflow">) {
    const { t, i18n } = useTranslation("workflows");

    const languages = workflow.audit_trail_languages
        .map((language) =>
            language.code === "en"
                ? t("approvals.english")
                : language.code === i18n.language
                  ? language.native_name
                  : language.name,
        )
        .join(t("approvals.languageSeparator"));

    return (
        <Box>
            <Text size="xs" c="dimmed">
                {t("approvals.auditTrailLanguages")}: {languages}
            </Text>
            <Text size="xs" c="dimmed">
                {t("approvals.settingsSavedWhenCreated")}
            </Text>
        </Box>
    );
}

function History({ history }: Pick<PageProps, "history">) {
    const { t } = useTranslation("workflows");

    return (
        <Box>
            <Stack gap="sm">
                <Group gap="xs">
                    <IconHistory size={18} stroke={1.5} />
                    <Title order={5}>{t("approvals.history")}</Title>
                </Group>

                {history.length === 0 ? (
                    <EmptyState
                        py="md"
                        icon={<IconHistory size={24} stroke={1.5} />}
                        description={t("approvals.nothingHasHappenedYet")}
                    />
                ) : (
                    <Stack gap={0}>
                        {history.map((entry, index) => (
                            <Box
                                key={entry.id}
                                py="sm"
                                style={
                                    index < history.length - 1
                                        ? {
                                              borderBottom:
                                                  "1px solid var(--mantine-color-default-border)",
                                          }
                                        : undefined
                                }
                            >
                                <Text size="sm" fw={500}>
                                    {entry.title}
                                </Text>
                                {entry.impersonator_name && (
                                    <Text size="xs" c="orange">
                                        {t("approvals.doneByImpersonating", {
                                            impersonatorName: entry.impersonator_name,
                                        })}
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
                                        <Trans
                                            t={t}
                                            i18nKey="approvals.fromIp"
                                            values={{ ip: entry.ip_address }}
                                            components={{
                                                ip: (
                                                    <IpAddress
                                                        ip={entry.ip_address}
                                                        browser={
                                                            entry.user_agent ??
                                                            t("approvals.browserUnknown")
                                                        }
                                                    />
                                                ),
                                            }}
                                        />
                                    )}
                                </Text>
                            </Box>
                        ))}
                    </Stack>
                )}
            </Stack>
        </Box>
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
    const { t } = useTranslation("workflows");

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
                        <Tooltip label={t("approvals.sha256")} openDelay={300}>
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
    const { t } = useTranslation("workflows");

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
                    url.POST("/workflows/{document_workflow}/signed-document", {
                        params: { path: { document_workflow: workflowId } },
                    }),
                    {},
                    {
                        preserveScroll: true,
                        onStart: () => setRetrying(true),
                        onFinish: () => setRetrying(false),
                    },
                )
            }
        >
            {t("approvals.retry")}
        </Button>
    );

    return waiting ? (
        <Tooltip label={t("approvals.itSBeingMade")}>
            <span>{button}</span>
        </Tooltip>
    ) : (
        button
    );
}

/** Once approved: the original the signatories approved, and the copy with their signatures. */
function ApprovedDocuments({ workflow }: Pick<PageProps, "workflow">) {
    const { t } = useTranslation("workflows");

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
                    label={t("approvals.signedCopy")}
                    name={
                        signed?.original_filename ??
                        (failedAt ? t("approvals.notMade") : t("approvals.beingPrepared"))
                    }
                    id={signed?.id}
                    details={
                        signed
                            ? t("approvals.signaturesStampedInAudit", {
                                  sizeBytes: formatBytes(signed.size_bytes),
                                  createdAt: formatDate(signed.created_at),
                              })
                            : failedAt
                              ? t("approvals.itCouldnTBe", { failedAt: formatDate(failedAt) })
                              : t("approvals.itSUsuallyReady")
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
                                      {t("approvals.downloadSignedPdf")}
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
                    label={t("approvals.original")}
                    name={original.original_filename}
                    id={original.id}
                    details={t("approvals.asUploadedUnchanged", {
                        sizeBytes: formatBytes(original.size_bytes),
                        uploadedAt: formatDate(original.uploaded_at),
                    })}
                    sha256={original.sha256}
                    action={
                        workflow.can.download && (
                            <Button
                                size="xs"
                                variant="default"
                                leftSection={<IconDownload size={14} />}
                                onClick={() => downloadDocument(original.id)}
                            >
                                {t("approvals.downloadOriginal")}
                            </Button>
                        )
                    }
                />
            </Stack>
        </Paper>
    );
}

export default function WorkflowApprovals({ workflow, levels, history }: PageProps) {
    const { t } = useTranslation("workflows");

    type Level = PageProps["levels"][number];
    type Approver = Level["approvers"][number];
    const signing = levels.flatMap((level) => level.approvers.map((approver) => approver.user_id));
    const [removing, setRemoving] = useState<{ approver: Approver; level: Level } | null>(null);
    const [adding, setAdding] = useState<Level | null>(null);
    const changing = workflow.can.change_signatories;

    return (
        <Stack gap="lg">
            <WorkflowChanges onChange={(id) => id === workflow.id && router.reload()} />
            <Anchor component={Link} href={url.GET("/workflows")} size="sm" c="dimmed">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    {t("approvals.backToWorkflows")}
                </Group>
            </Anchor>

            <PageHeader
                title={workflow.name}
                meta={<DocumentId id={workflow.id} label={t("approvals.workflowId")} icon />}
                description={t("approvals.createdByOn", {
                    name: workflow.created_by.name,
                    createdAt: formatDate(workflow.created_at),
                })}
                actions={
                    <Group gap="xs">
                        {workflow.can.update && (
                            <Button
                                size="xs"
                                variant="light"
                                leftSection={<IconPencilCheck size={14} />}
                                onClick={() =>
                                    router.visit(
                                        url.GET(
                                            "/workflows/{document_workflow}/signature-placement",
                                            {
                                                params: {
                                                    path: { document_workflow: workflow.id },
                                                },
                                            },
                                        ),
                                    )
                                }
                            >
                                {t("approvals.continueSignaturePlacement")}
                            </Button>
                        )}
                        {workflow.can.place_new_boxes && (
                            <Button
                                size="xs"
                                variant="light"
                                color="orange"
                                leftSection={<IconPencilCheck size={14} />}
                                onClick={() =>
                                    router.visit(
                                        url.GET(
                                            "/workflows/{document_workflow}/signature-placement",
                                            {
                                                params: {
                                                    path: { document_workflow: workflow.id },
                                                },
                                            },
                                        ),
                                    )
                                }
                            >
                                {t("approvals.placeNewSignatoriesBoxes")}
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
                    <Stack gap="lg">
                        <History history={history} />
                        <Settings workflow={workflow} />
                    </Stack>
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
