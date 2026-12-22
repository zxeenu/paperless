import { Link, router } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Badge,
    Box,
    Button,
    Center,
    Group,
    Image,
    Modal,
    Paper,
    PasswordInput,
    Splitter,
    Stack,
    Text,
    Textarea,
    TextInput,
    Title,
} from "@mantine/core";
import { useLocalStorage, useMediaQuery } from "@mantine/hooks";
import {
    IconArrowLeft,
    IconCircleCheck,
    IconCircleX,
    IconClockHour4,
    IconDeviceMobile,
    IconFileText,
    IconLock,
    IconSignature,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import ApprovalTimeline from "@/components/ApprovalTimeline";
import DocumentId from "@/components/DocumentId";
import PageHeader from "@/components/PageHeader";
import PdfReviewViewer from "@/components/PdfReviewViewer";
import { WorkflowStatusBadge, WorkflowTypeBadge } from "@/components/WorkflowBadges";
import WorkflowChanges from "@/components/WorkflowChanges";
import i18n from "@/i18n";
import { api } from "@/lib/api";
import { formatDate } from "@/lib/format";
import { paneSplitterStyles } from "@/lib/splitter";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["WorkflowReviewPageProps"];
type DecisionRequest = components["schemas"]["DecisionRequest"];
type IdentityConfirmation = components["schemas"]["IdentityConfirmation"];
type ReviewField = components["schemas"]["ReviewField"];

/** The most a text box takes, as the server allows. */
const MAX_TEXT_CHARS = 200;

const signsWithImage = (field: ReviewField) =>
    field.type === "signature" || field.type === "initials";

/// The decision wasn't saved; `status` 428 means it needs the person to confirm it's them.
class DecisionError extends Error {
    constructor(
        message: string,
        readonly status: number,
    ) {
        super(message);
    }
}

async function sendDecision(workflowId: string, body: DecisionRequest) {
    const { error, response } = await api.POST("/workflows/{document_workflow}/decision", {
        params: { path: { document_workflow: workflowId } },
        headers: { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" },
        body,
    });

    if (error) {
        const { message } = error as { message?: unknown };
        throw new DecisionError(
            typeof message === "string" ? message : i18n.t("workflows:review.yourDecisionCouldnT"),
            response.status,
        );
    }

    router.visit(url.GET("/signatures"));
}

/** The code or password a signatory gives to confirm it's them, when their organization asks. */
function IdentityInput({
    method,
    value,
    onChange,
    focused = false,
}: {
    method: IdentityConfirmation;
    value: string;
    onChange: (value: string) => void;
    /** Takes the focus when its dialog opens. */
    focused?: boolean;
}) {
    const { t } = useTranslation("workflows");

    return method === "two_factor" ? (
        <TextInput
            label={t("review.codeFromYourAuthenticator")}
            description={t("review.yourOrganizationAsksYou")}
            placeholder="123456"
            leftSection={<IconDeviceMobile size={16} />}
            inputMode="numeric"
            autoComplete="one-time-code"
            maxLength={8}
            value={value}
            onChange={(event) => onChange(event.currentTarget.value)}
            data-autofocus={focused || undefined}
        />
    ) : (
        <PasswordInput
            label={t("review.yourPassword")}
            description={t("review.yourOrganizationAsksYou")}
            leftSection={<IconLock size={16} />}
            autoComplete="current-password"
            value={value}
            onChange={(event) => onChange(event.currentTarget.value)}
            data-autofocus={focused || undefined}
        />
    );
}

function confirmedWith(method: IdentityConfirmation | null | undefined) {
    switch (method) {
        case "two_factor":
            return i18n.t("workflows:review.youConfirmedItWas");
        case "password":
            return i18n.t("workflows:review.youConfirmedItWas2");
        default:
            return "";
    }
}

function DecisionState({ participation }: { participation: PageProps["participation"] }) {
    const { t } = useTranslation("workflows");

    if (participation.status === "approved") {
        return (
            <Alert color="teal" variant="light" icon={<IconCircleCheck size={18} />}>
                {t("review.youApprovedThis", {
                    decidedAt: formatDate(participation.decided_at),
                    identityConfirmedWith: confirmedWith(participation.identity_confirmed_with),
                })}
            </Alert>
        );
    }

    if (participation.status === "rejected") {
        return (
            <Alert color="red" variant="light" icon={<IconCircleX size={18} />}>
                {t(
                    participation.rejection_reason
                        ? "review.rejectedWithReason"
                        : "review.rejected",
                    {
                        date: formatDate(participation.decided_at),
                        reason: participation.rejection_reason,
                    },
                )}{" "}
                {confirmedWith(participation.identity_confirmed_with)}
            </Alert>
        );
    }

    return (
        <Alert color="gray" variant="light" icon={<IconClockHour4 size={18} />}>
            {t("review.itIsnTYour", { levelName: participation.level_name })}
        </Alert>
    );
}

function SignaturePreview({ review }: { review: NonNullable<PageProps["electronic_signature"]> }) {
    const { t } = useTranslation("workflows");

    const signed = review.fields.filter(signsWithImage);
    const pages = [...new Set(signed.map((field) => field.page))];

    return (
        <Stack gap="xs">
            <Text size="sm" fw={500}>
                {t("review.yourSignature")}
            </Text>
            <Center
                h={90}
                p="xs"
                style={{
                    border: "1px dashed var(--mantine-color-default-border)",
                    borderRadius: "var(--mantine-radius-sm)",
                    background: review.saved_signature ? "white" : undefined,
                }}
            >
                {review.saved_signature ? (
                    <Image
                        src={review.saved_signature.url}
                        alt={t("review.yourSavedSignature")}
                        h="100%"
                        fit="contain"
                    />
                ) : (
                    <IconSignature size={28} stroke={1.5} color="gray" />
                )}
            </Center>
            <Text size="xs" c="dimmed">
                {t(
                    pages.length === 0
                        ? "review.fills"
                        : pages.length === 1
                          ? "review.fillsOnPage"
                          : "review.fillsOnPages",
                    { count: signed.length, pages: pages.join(", ") },
                )}
            </Text>
            {!review.saved_signature && (
                <Alert color="orange" variant="light" p="xs">
                    <Group justify="space-between" gap="xs">
                        <Text size="xs">{t("review.saveSignatureFirst")}</Text>
                        <Button
                            component={Link}
                            href={url.GET("/signatures")}
                            size="compact-xs"
                            leftSection={<IconSignature size={12} />}
                        >
                            {t("review.goToSignatures")}
                        </Button>
                    </Group>
                </Alert>
            )}
        </Stack>
    );
}

/** What the signatory types into each of their text boxes, labelled by page. */
function TextBoxInputs({
    fields,
    texts,
    onChange,
    onFocus,
    disabled,
}: {
    fields: ReviewField[];
    texts: Record<string, string>;
    onChange: (id: string, value: string) => void;
    onFocus: (field: ReviewField) => void;
    disabled: boolean;
}) {
    const { t } = useTranslation("workflows");

    const label = (field: ReviewField) => {
        const onPage = fields.filter((other) => other.page === field.page);
        return onPage.length === 1
            ? t("review.page", { page: field.page })
            : t("review.pageBox", { page: field.page, box: onPage.indexOf(field) + 1 });
    };

    return (
        <Stack gap="xs">
            <Text size="sm" fw={500}>
                {t("review.yourTextBoxes", { count: fields.length })}
            </Text>
            {fields.map((field) => (
                <TextInput
                    key={field.id}
                    label={label(field)}
                    withAsterisk={field.required}
                    value={texts[field.id] ?? ""}
                    onChange={(event) => onChange(field.id, event.currentTarget.value)}
                    onFocus={() => onFocus(field)}
                    maxLength={MAX_TEXT_CHARS}
                    disabled={disabled}
                    size="xs"
                />
            ))}
            <Text size="xs" c="dimmed">
                {t("review.printed", { count: fields.length })}
            </Text>
        </Stack>
    );
}

function RejectModal({
    opened,
    onClose,
    onReject,
    confirmWith,
}: {
    opened: boolean;
    onClose: () => void;
    onReject: (reason: string, confirmation: string) => Promise<void>;
    confirmWith: IdentityConfirmation | null;
}) {
    const { t } = useTranslation("workflows");

    const [reason, setReason] = useState("");
    const [confirmation, setConfirmation] = useState("");
    const [error, setError] = useState<string | null>(null);
    const [sending, setSending] = useState(false);

    async function submit() {
        if (!reason.trim()) {
            setError(t("review.giveAReasonFor"));
            return;
        }

        setSending(true);
        setError(null);

        try {
            await onReject(reason.trim(), confirmation);
        } catch (caught) {
            setConfirmation("");
            setError(caught instanceof Error ? caught.message : t("review.theRejectionCouldnT"));
        } finally {
            setSending(false);
        }
    }

    return (
        <Modal opened={opened} onClose={onClose} title={t("review.rejectThisDocument")}>
            <Stack gap="sm">
                <Text size="sm" c="dimmed">
                    {t("review.rejectingEndsTheWorkflow")}
                </Text>
                <Textarea
                    label={t("review.reason")}
                    placeholder={t("review.whatNeedsToChange")}
                    autosize
                    minRows={3}
                    maxLength={1000}
                    value={reason}
                    onChange={(event) => setReason(event.currentTarget.value)}
                    data-autofocus
                />
                {confirmWith && (
                    <IdentityInput
                        method={confirmWith}
                        value={confirmation}
                        onChange={setConfirmation}
                    />
                )}
                {error && (
                    <Text size="sm" c="red">
                        {error}
                    </Text>
                )}
                <Group justify="flex-end">
                    <Button variant="default" onClick={onClose}>
                        {t("review.cancel")}
                    </Button>
                    <Button color="red" loading={sending} onClick={submit}>
                        {t("review.reject")}
                    </Button>
                </Group>
            </Stack>
        </Modal>
    );
}

function ApproveModal({
    opened,
    onClose,
    onApprove,
    confirmWith,
    signing,
    filename,
}: {
    opened: boolean;
    onClose: () => void;
    onApprove: (confirmation: string) => Promise<void>;
    confirmWith: IdentityConfirmation | null;
    signing: PageProps["electronic_signature"];
    filename: string;
}) {
    const { t } = useTranslation("workflows");

    const [confirmation, setConfirmation] = useState("");
    const [error, setError] = useState<string | null>(null);
    const [sending, setSending] = useState(false);

    async function submit(event: FormEvent) {
        event.preventDefault();
        setSending(true);
        setError(null);

        try {
            await onApprove(confirmation);
        } catch (caught) {
            setConfirmation("");
            setError(caught instanceof Error ? caught.message : t("review.yourApprovalCouldnT"));
        } finally {
            setSending(false);
        }
    }

    return (
        <Modal
            opened={opened}
            onClose={onClose}
            title={signing ? t("review.approveAndSign") : t("review.approve")}
        >
            <Stack
                component="form"
                gap="sm"
                onSubmit={submit}
                // The Enter that opened this, still held down, mustn't also sign.
                onKeyDown={(event) => {
                    if (event.key === "Enter" && event.repeat) event.preventDefault();
                }}
            >
                <Text size="sm">
                    {signing
                        ? t("review.yourSavedSignatureWill", {
                              count: signing.fields.length,
                              filename,
                          })
                        : t("review.youApprove", { filename })}
                </Text>
                {confirmWith && (
                    <IdentityInput
                        method={confirmWith}
                        value={confirmation}
                        onChange={setConfirmation}
                        focused
                    />
                )}
                {error && (
                    <Text size="sm" c="red">
                        {error}
                    </Text>
                )}
                <Group justify="flex-end">
                    <Button variant="default" onClick={onClose}>
                        {t("review.cancel")}
                    </Button>
                    <Button
                        type="submit"
                        color="teal"
                        loading={sending}
                        data-autofocus={!confirmWith || undefined}
                    >
                        {signing ? t("review.approveAndSign2") : t("review.approve2")}
                    </Button>
                </Group>
            </Stack>
        </Modal>
    );
}

/** What a box will hold on the signed copy: the signature, the day it's signed, or the text. */
function BoxPreview({
    field,
    signatureUrl,
    text,
}: {
    field: ReviewField;
    signatureUrl?: string | null;
    text?: string;
}) {
    const { t } = useTranslation("workflows");

    if (signsWithImage(field)) {
        return signatureUrl ? (
            <Image src={signatureUrl} alt="" h="100%" fit="contain" />
        ) : (
            <Text size="xs" c="blue" fw={500}>
                {t("review.signHere")}
            </Text>
        );
    }
    if (field.type === "date" || field.type === "date_utc") {
        return (
            <Text size="xs" c="blue" fw={500}>
                {field.type === "date_utc" ? t("review.dateSignedUtc") : t("review.dateSigned")}
            </Text>
        );
    }

    return text?.trim() ? (
        <Text size="sm" c="dark" truncate px={4} style={{ width: "100%" }}>
            {text}
        </Text>
    ) : (
        <Text size="xs" c="blue" fw={500}>
            {field.required ? t("review.typeInThePanel") : t("review.optionalText")}
        </Text>
    );
}

function approverCount(levels: PageProps["levels"]) {
    return levels.reduce((count, level) => count + level.approvers.length, 0);
}

function approvedCount(levels: PageProps["levels"]) {
    return levels.reduce(
        (count, level) =>
            count + level.approvers.filter((approver) => approver.status === "approved").length,
        0,
    );
}

export default function WorkflowReview({
    workflow,
    document,
    participation,
    electronic_signature: signing,
    levels,
}: PageProps) {
    const { t } = useTranslation("workflows");

    const [page, setPage] = useState(signing?.fields[0]?.page ?? 1);
    const [rejecting, setRejecting] = useState(false);
    const [approving, setApproving] = useState(false);
    const [mustConfirm, setMustConfirm] = useState(participation.must_confirm_identity);
    // Side by side needs room for a readable page and the decision; below that they stack.
    const sideBySide = useMediaQuery("(min-width: 62em)", true);
    const [documentShare, setDocumentShare] = useLocalStorage({
        key: "review.document-share",
        defaultValue: 67,
        getInitialValueInEffect: false,
    });
    const [texts, setTexts] = useState<Record<string, string>>({});

    const textFields = (signing?.fields ?? []).filter((field) => field.type === "text");
    const missingText = textFields.some(
        (field) => field.required && !(texts[field.id] ?? "").trim(),
    );

    // Someone added while it runs has no boxes until they're placed.
    const awaitingBoxes = Boolean(signing) && signing?.fields.length === 0;
    const canApprove =
        participation.can_decide &&
        !awaitingBoxes &&
        !missingText &&
        (!signing || Boolean(signing.saved_signature));
    const confirmWith = mustConfirm ? participation.confirms_identity_with : null;

    async function decide(body: DecisionRequest) {
        try {
            await sendDecision(workflow.id, body);
        } catch (caught) {
            // Their last confirmation ran out while the page was open: ask for it now.
            if (caught instanceof DecisionError && caught.status === 428) {
                setMustConfirm(true);
            }
            throw caught;
        }
    }

    const documentPane = (
        <PdfReviewViewer
            url={document.url}
            boxes={signing?.fields ?? []}
            renderBox={(field) => (
                <BoxPreview
                    field={field}
                    signatureUrl={signing?.saved_signature?.url}
                    text={texts[field.id]}
                />
            )}
            page={page}
            onPageChange={setPage}
        />
    );
    const decisionPane = (
        <Stack gap="lg" pos="sticky" top={80}>
            <Paper withBorder radius="sm" p="md">
                <Stack gap="md">
                    <Box>
                        <Title order={4}>{t("review.yourDecision")}</Title>
                        <Group gap="xs" mt={4}>
                            <Text size="xs" c="dimmed">
                                {participation.level_name}
                            </Text>
                            {participation.can_decide && (
                                <Badge size="xs" variant="light">
                                    {t("review.waitingForYou")}
                                </Badge>
                            )}
                        </Group>
                    </Box>

                    {signing && <SignaturePreview review={signing} />}

                    {textFields.length > 0 && participation.can_decide && (
                        <TextBoxInputs
                            fields={textFields}
                            texts={texts}
                            onChange={(id, value) =>
                                setTexts((current) => ({ ...current, [id]: value }))
                            }
                            onFocus={(field) => setPage(field.page)}
                            disabled={awaitingBoxes}
                        />
                    )}

                    {participation.can_decide && awaitingBoxes && (
                        <Alert color="orange" variant="light" p="xs">
                            <Text size="xs">{t("review.yourSignatureBoxesHaven")}</Text>
                        </Alert>
                    )}

                    {participation.can_decide ? (
                        <Stack gap="xs">
                            <Button
                                color="teal"
                                leftSection={<IconSignature size={16} />}
                                disabled={!canApprove}
                                onClick={() => setApproving(true)}
                            >
                                {signing ? t("review.approveAndSign2") : t("review.approve2")}
                            </Button>
                            <Button
                                variant="default"
                                color="red"
                                leftSection={<IconCircleX size={16} />}
                                onClick={() => setRejecting(true)}
                            >
                                {t("review.reject")}
                            </Button>
                        </Stack>
                    ) : (
                        <DecisionState participation={participation} />
                    )}
                </Stack>
            </Paper>

            <Paper withBorder radius="sm" p="md">
                <Stack gap="md">
                    <Group justify="space-between">
                        <Title order={4}>{t("review.approvals")}</Title>
                        <Text size="xs" c="dimmed">
                            {t("review.ofApproved", {
                                approved: approvedCount(levels),
                                total: approverCount(levels),
                            })}
                        </Text>
                    </Group>
                    <ApprovalTimeline levels={levels} compact />
                </Stack>
            </Paper>
        </Stack>
    );

    return (
        <Stack gap="lg">
            <WorkflowChanges onChange={(id) => id === workflow.id && router.reload()} />
            <Anchor component={Link} href={url.GET("/signatures")} size="sm" c="dimmed">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    {t("review.backToSignatures")}
                </Group>
            </Anchor>

            <PageHeader
                title={workflow.name}
                description={t("review.requestedBy", {
                    requestedBy: workflow.requested_by,
                    levelName: participation.level_name,
                })}
            />

            <Group gap="xs">
                <WorkflowStatusBadge status={workflow.status} />
                <WorkflowTypeBadge type={workflow.type} />
                <Group gap={4} wrap="nowrap" align="flex-start">
                    <IconFileText size={14} stroke={1.5} color="gray" style={{ marginTop: 3 }} />
                    <Box style={{ minWidth: 0 }}>
                        <Text size="sm" c="dimmed" lineClamp={1}>
                            {document.original_filename}
                        </Text>
                        <DocumentId id={document.id} />
                    </Box>
                </Group>
            </Group>

            {sideBySide ? (
                <Splitter
                    lineSize={16}
                    styles={paneSplitterStyles}
                    getHandleProps={() => ({
                        "aria-label": t("review.resizePanes"),
                        title: t("review.dragToResize"),
                    })}
                    onResizeEnd={(_, sizes) =>
                        setDocumentShare(Number.parseFloat(String(sizes[0])))
                    }
                >
                    <Splitter.Pane defaultSize={documentShare} min={45}>
                        {documentPane}
                    </Splitter.Pane>
                    <Splitter.Pane defaultSize={100 - documentShare} min={25} max={55}>
                        {decisionPane}
                    </Splitter.Pane>
                </Splitter>
            ) : (
                <Stack gap="lg">
                    {decisionPane}
                    {documentPane}
                </Stack>
            )}

            <RejectModal
                opened={rejecting}
                onClose={() => setRejecting(false)}
                onReject={(reason, confirmation) =>
                    decide({ decision: "reject", reason, confirmation: confirmation || null })
                }
                confirmWith={confirmWith}
            />

            <ApproveModal
                opened={approving}
                onClose={() => setApproving(false)}
                onApprove={(confirmation) =>
                    decide({
                        decision: "approve",
                        confirmation: confirmation || null,
                        texts: textFields
                            .map((field) => ({
                                field_id: field.id,
                                value: (texts[field.id] ?? "").trim(),
                            }))
                            .filter((typed) => typed.value !== ""),
                    })
                }
                confirmWith={confirmWith}
                signing={signing}
                filename={document.original_filename}
            />
        </Stack>
    );
}
