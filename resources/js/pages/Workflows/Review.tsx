import { Link, router } from "@inertiajs/react";
import {
    Alert,
    Anchor,
    Badge,
    Box,
    Button,
    Center,
    Grid,
    Group,
    Image,
    Modal,
    Paper,
    PasswordInput,
    Stack,
    Text,
    Textarea,
    TextInput,
    Title,
} from "@mantine/core";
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
import { useState } from "react";
import ApprovalTimeline from "@/components/ApprovalTimeline";
import DocumentId from "@/components/DocumentId";
import PageHeader from "@/components/PageHeader";
import PdfReviewViewer from "@/components/PdfReviewViewer";
import { WorkflowStatusBadge, WorkflowTypeBadge } from "@/components/WorkflowBadges";
import WorkflowChanges from "@/components/WorkflowChanges";
import { api } from "@/lib/api";
import { formatDate } from "@/lib/format";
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
            typeof message === "string" ? message : "Your decision couldn't be saved.",
            response.status,
        );
    }

    router.visit("/signatures");
}

/** The code or password a signatory gives to confirm it's them, when their organization asks. */
function IdentityInput({
    method,
    value,
    onChange,
}: {
    method: IdentityConfirmation;
    value: string;
    onChange: (value: string) => void;
}) {
    return method === "two_factor" ? (
        <TextInput
            label="Code from your authenticator app"
            description="Your organization asks you to confirm it's you before you decide."
            placeholder="123456"
            leftSection={<IconDeviceMobile size={16} />}
            inputMode="numeric"
            autoComplete="one-time-code"
            maxLength={8}
            value={value}
            onChange={(event) => onChange(event.currentTarget.value)}
        />
    ) : (
        <PasswordInput
            label="Your password"
            description="Your organization asks you to confirm it's you before you decide."
            leftSection={<IconLock size={16} />}
            autoComplete="current-password"
            value={value}
            onChange={(event) => onChange(event.currentTarget.value)}
        />
    );
}

function confirmedWith(method: IdentityConfirmation | null | undefined) {
    switch (method) {
        case "two_factor":
            return " You confirmed it was you with a code.";
        case "password":
            return " You confirmed it was you with your password.";
        default:
            return "";
    }
}

function DecisionState({ participation }: { participation: PageProps["participation"] }) {
    if (participation.status === "approved") {
        return (
            <Alert color="teal" variant="light" icon={<IconCircleCheck size={18} />}>
                You approved this {formatDate(participation.decided_at)}.
                {confirmedWith(participation.identity_confirmed_with)}
            </Alert>
        );
    }

    if (participation.status === "rejected") {
        return (
            <Alert color="red" variant="light" icon={<IconCircleX size={18} />}>
                You rejected this {formatDate(participation.decided_at)}
                {participation.rejection_reason && `: “${participation.rejection_reason}”`}.
                {confirmedWith(participation.identity_confirmed_with)}
            </Alert>
        );
    }

    return (
        <Alert color="gray" variant="light" icon={<IconClockHour4 size={18} />}>
            It isn't your turn yet. You'll be notified when {participation.level_name} starts.
        </Alert>
    );
}

function SignaturePreview({ review }: { review: NonNullable<PageProps["electronic_signature"]> }) {
    const signed = review.fields.filter(signsWithImage);
    const pages = [...new Set(signed.map((field) => field.page))];
    const boxes = `${signed.length} signature ${signed.length === 1 ? "box" : "boxes"}`;

    return (
        <Stack gap="xs">
            <Text size="sm" fw={500}>
                Your signature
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
                        alt="Your saved signature"
                        h="100%"
                        fit="contain"
                    />
                ) : (
                    <IconSignature size={28} stroke={1.5} color="gray" />
                )}
            </Center>
            <Text size="xs" c="dimmed">
                Fills {boxes}
                {pages.length > 0 && ` on page${pages.length === 1 ? "" : "s"} ${pages.join(", ")}`}
                .
            </Text>
            {!review.saved_signature && (
                <Alert color="orange" variant="light" p="xs">
                    <Text size="xs">
                        Save your signature before signing.{" "}
                        <Anchor component={Link} href="/signatures" size="xs">
                            Go to Signatures
                        </Anchor>
                    </Text>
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
    const label = (field: ReviewField) => {
        const onPage = fields.filter((other) => other.page === field.page);
        return onPage.length === 1
            ? `Page ${field.page}`
            : `Page ${field.page}, box ${onPage.indexOf(field) + 1}`;
    };

    return (
        <Stack gap="xs">
            <Text size="sm" fw={500}>
                Your text {fields.length === 1 ? "box" : "boxes"}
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
                Printed in the {fields.length === 1 ? "box" : "boxes"} on the signed copy, as typed.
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
    const [reason, setReason] = useState("");
    const [confirmation, setConfirmation] = useState("");
    const [error, setError] = useState<string | null>(null);
    const [sending, setSending] = useState(false);

    async function submit() {
        if (!reason.trim()) {
            setError("Give a reason for rejecting.");
            return;
        }

        setSending(true);
        setError(null);

        try {
            await onReject(reason.trim(), confirmation);
        } catch (caught) {
            setConfirmation("");
            setError(caught instanceof Error ? caught.message : "The rejection couldn't be saved.");
        } finally {
            setSending(false);
        }
    }

    return (
        <Modal opened={opened} onClose={onClose} title="Reject this document?">
            <Stack gap="sm">
                <Text size="sm" c="dimmed">
                    Rejecting ends the workflow for everyone. The requester sees your reason.
                </Text>
                <Textarea
                    label="Reason"
                    placeholder="What needs to change?"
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
                        Cancel
                    </Button>
                    <Button color="red" loading={sending} onClick={submit}>
                        Reject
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
    const [confirmation, setConfirmation] = useState("");
    const [error, setError] = useState<string | null>(null);
    const [sending, setSending] = useState(false);

    async function submit() {
        setSending(true);
        setError(null);

        try {
            await onApprove(confirmation);
        } catch (caught) {
            setConfirmation("");
            setError(caught instanceof Error ? caught.message : "Your approval couldn't be saved.");
        } finally {
            setSending(false);
        }
    }

    return (
        <Modal opened={opened} onClose={onClose} title={signing ? "Approve and sign?" : "Approve?"}>
            <Stack gap="sm">
                <Text size="sm">
                    {signing
                        ? `Your saved signature will fill your ${signing.fields.length === 1 ? "box" : "boxes"} on “${filename}”.`
                        : `You approve “${filename}”.`}
                </Text>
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
                        Cancel
                    </Button>
                    <Button color="teal" loading={sending} onClick={submit}>
                        {signing ? "Approve and sign" : "Approve"}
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
    if (signsWithImage(field)) {
        return signatureUrl ? (
            <Image src={signatureUrl} alt="" h="100%" fit="contain" />
        ) : (
            <Text size="xs" c="blue" fw={500}>
                Sign here
            </Text>
        );
    }
    if (field.type === "date" || field.type === "date_utc") {
        return (
            <Text size="xs" c="blue" fw={500}>
                {field.type === "date_utc" ? "Date signed (UTC)" : "Date signed"}
            </Text>
        );
    }

    return text?.trim() ? (
        <Text size="sm" c="dark" truncate px={4} style={{ width: "100%" }}>
            {text}
        </Text>
    ) : (
        <Text size="xs" c="blue" fw={500}>
            {field.required ? "Type in the panel" : "Optional text"}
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
    const [page, setPage] = useState(signing?.fields[0]?.page ?? 1);
    const [rejecting, setRejecting] = useState(false);
    const [approving, setApproving] = useState(false);
    const [mustConfirm, setMustConfirm] = useState(participation.must_confirm_identity);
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

    return (
        <Stack gap="lg">
            <WorkflowChanges onChange={(id) => id === workflow.id && router.reload()} />
            <Anchor component={Link} href="/signatures" size="sm" c="dimmed">
                <Group gap={4}>
                    <IconArrowLeft size={14} />
                    Signatures
                </Group>
            </Anchor>

            <PageHeader
                title={workflow.name}
                description={`Requested by ${workflow.requested_by} · ${participation.level_name}`}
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

            <Grid gap="lg">
                <Grid.Col span={{ base: 12, md: 8 }} order={{ base: 2, md: 1 }}>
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
                </Grid.Col>

                <Grid.Col span={{ base: 12, md: 4 }} order={{ base: 1, md: 2 }}>
                    <Stack gap="lg" pos="sticky" top={80}>
                        <Paper withBorder radius="sm" p="md">
                            <Stack gap="md">
                                <Box>
                                    <Title order={4}>Your decision</Title>
                                    <Group gap="xs" mt={4}>
                                        <Text size="xs" c="dimmed">
                                            {participation.level_name}
                                        </Text>
                                        {participation.can_decide && (
                                            <Badge size="xs" variant="light">
                                                Waiting for you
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
                                        <Text size="xs">
                                            Your signature boxes haven't been placed yet. You'll be
                                            told when they are, and can sign then.
                                        </Text>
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
                                            {signing ? "Approve and sign" : "Approve"}
                                        </Button>
                                        <Button
                                            variant="default"
                                            color="red"
                                            leftSection={<IconCircleX size={16} />}
                                            onClick={() => setRejecting(true)}
                                        >
                                            Reject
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
                                    <Title order={4}>Approvals</Title>
                                    <Text size="xs" c="dimmed">
                                        {approvedCount(levels)} of {approverCount(levels)} approved
                                    </Text>
                                </Group>
                                <ApprovalTimeline levels={levels} compact />
                            </Stack>
                        </Paper>
                    </Stack>
                </Grid.Col>
            </Grid>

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
