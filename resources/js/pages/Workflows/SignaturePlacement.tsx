import { router } from "@inertiajs/react";
import {
    Alert,
    Badge,
    Box,
    Button,
    Center,
    Group,
    Loader,
    Paper,
    Stack,
    Text,
    ThemeIcon,
    Title,
    Tooltip,
} from "@mantine/core";
import { useLocalStorage, useMediaQuery } from "@mantine/hooks";
import { modals } from "@mantine/modals";
import {
    IconArrowLeft,
    IconCheck,
    IconFileText,
    IconPlayerPlay,
    IconUsers,
} from "@tabler/icons-react";
import {
    type KeyboardEvent,
    lazy,
    type PointerEvent,
    Suspense,
    useMemo,
    useRef,
    useState,
} from "react";
import DocumentId from "@/components/DocumentId";
import type {
    WorkflowLevel,
    WorkflowSignatory,
} from "@/components/ElectronicSignatureWorkflowBuilder";
import type { SignatureField } from "@/components/PdfSignaturePlacement";
import SignatureWorkflowSidebar from "@/components/SignatureWorkflowSidebar";
import { api } from "@/lib/api";
import { describeMissingBoxes, startWorkflow } from "@/lib/workflows";
import type { components } from "@/types/api";

const SIDEBAR_WIDTH = { min: 260, default: 300, max: 560 };

const clampSidebarWidth = (width: number) =>
    Math.round(Math.min(SIDEBAR_WIDTH.max, Math.max(SIDEBAR_WIDTH.min, width)));

const PdfSignaturePlacement = lazy(() => import("@/components/PdfSignaturePlacement"));

type PageProps = components["schemas"]["SignaturePlacementPageProps"];
type PlacementField = components["schemas"]["PlacementField"];

export default function SignaturePlacementPage({
    workflow,
    document,
    levels: placementLevels,
    fields: savedFields,
    running,
}: PageProps) {
    // The placement UI identifies people by user; the server stores boxes per participant.
    // Each user appears in a workflow once, so the two map one to one.
    const participants = useMemo(
        () => placementLevels.flatMap((level) => level.participants),
        [placementLevels],
    );

    // While it runs, only signatories added since can get boxes; everyone else's are locked.
    const editable = useMemo(
        () => participants.filter((participant) => participant.editable),
        [participants],
    );

    const signatories: WorkflowSignatory[] = useMemo(
        () => editable.map(({ user_id, name, email }) => ({ id: user_id, name, email })),
        [editable],
    );

    const levels: WorkflowLevel[] = useMemo(
        () =>
            placementLevels
                .map((level) => ({
                    id: level.id,
                    name: level.name,
                    signatories: level.participants
                        .filter((participant) => participant.editable)
                        .map((participant) => participant.user_id),
                }))
                .filter((level) => level.signatories.length > 0),
        [placementLevels],
    );

    function toSignatureFields(placed: PlacementField[]): SignatureField[] {
        return placed.flatMap((field) => {
            const participant = participants.find((item) => item.id === field.participant_id);

            if (!participant) return [];

            return [
                {
                    id: field.id,
                    signatoryId: participant.user_id,
                    page: field.page,
                    x: field.x,
                    y: field.y,
                    width: field.width,
                    height: field.height,
                    rotation: field.rotation,
                    type: field.type,
                    required: field.required,
                    locked: !participant.editable,
                    label: participant.name,
                },
            ];
        });
    }

    const [fields, setFieldsState] = useState<SignatureField[]>(() =>
        toSignatureFields(savedFields),
    );
    const [selectedSignatory, setSelectedSignatory] = useState<string | null>(
        signatories[0]?.id ?? null,
    );
    const [dirty, setDirty] = useState(false);
    // Side by side needs room for the sidebar and a readable page; below that they stack.
    const sideBySide = useMediaQuery("(min-width: 62em)", true);
    const touch = useMediaQuery("(pointer: coarse)", false);
    const [sidebarWidth, setSidebarWidth] = useLocalStorage({
        key: "signature-placement.sidebar-width",
        defaultValue: SIDEBAR_WIDTH.default,
        getInitialValueInEffect: false,
    });
    const [saving, setSaving] = useState(false);
    const [saveError, setSaveError] = useState<string | null>(null);
    const [starting, setStarting] = useState(false);
    const [startError, setStartError] = useState<string | null>(null);

    function setFields(next: SignatureField[] | ((current: SignatureField[]) => SignatureField[])) {
        setFieldsState(next);
        setDirty(true);
    }

    // Date and text boxes go beside a signature; only a signature box is somewhere to sign.
    const canSign = useMemo(
        () =>
            new Set(
                fields
                    .filter((field) => field.type === "signature" || field.type === "initials")
                    .map((field) => field.signatoryId),
            ),
        [fields],
    );

    const assignedSignatories = useMemo(
        () => signatories.filter((person) => canSign.has(person.id)),
        [canSign, signatories],
    );

    const completedLevels = useMemo(
        () =>
            levels.filter(
                (level) =>
                    level.signatories.length > 0 &&
                    level.signatories.every((id) => canSign.has(id)),
            ),
        [levels, canSign],
    );

    const allPlacementComplete =
        signatories.length > 0 && assignedSignatories.length === signatories.length;

    function savePlacement() {
        if (!running) {
            void persistPlacement();
            return;
        }

        // On a running workflow, saved boxes are final: others may already have seen the document.
        const placing = signatories
            .filter((person) =>
                fields.some((field) => !field.locked && field.signatoryId === person.id),
            )
            .map((person) => person.name);
        if (placing.length === 0) {
            setSaveError("Place at least one box for a new signatory before saving.");
            return;
        }

        modals.openConfirmModal({
            title: "Save these boxes for good?",
            children: (
                <Stack gap="xs">
                    <Text size="sm">
                        You're saving the signature boxes for {placing.join(", ")}.
                    </Text>
                    <Text size="sm">
                        This workflow is running, so once saved they can't be moved, resized or
                        removed. Check each box is where it should be.
                    </Text>
                </Stack>
            ),
            labels: { confirm: "Save for good", cancel: "Keep editing" },
            confirmProps: { color: "orange" },
            onConfirm: () => void persistPlacement(),
        });
    }

    async function persistPlacement() {
        setSaving(true);
        setSaveError(null);

        try {
            const { data, error } = await api.PUT("/workflows/{document_workflow}/fields", {
                params: { path: { document_workflow: workflow.id } },
                headers: {
                    Accept: "application/json",
                    "X-Requested-With": "XMLHttpRequest",
                },
                body: {
                    fields: fields.flatMap((field) => {
                        const participant = editable.find(
                            (item) => item.user_id === field.signatoryId,
                        );

                        if (!participant || field.locked) return [];

                        return [
                            {
                                participant_id: participant.id,
                                page: field.page,
                                x: field.x,
                                y: field.y,
                                width: field.width,
                                height: field.height,
                                rotation: Math.round(field.rotation),
                                type: field.type,
                                required: field.required,
                            },
                        ];
                    }),
                },
            });

            if (error || !data) {
                throw new Error(error?.message ?? "Could not save the placement.");
            }

            setFieldsState(toSignatureFields(data.fields));
            setDirty(false);
            if (running) router.visit(`/workflows/${workflow.id}/approvals`);
        } catch (caught) {
            setSaveError(
                caught instanceof Error ? caught.message : "Could not save the placement.",
            );
        } finally {
            setSaving(false);
        }
    }

    // The server checks what's saved, so unsaved boxes have to be saved first.
    const startBlockedReason = dirty
        ? "Save your placement before starting."
        : allPlacementComplete
          ? null
          : describeMissingBoxes(
                signatories
                    .filter((person) => !assignedSignatories.includes(person))
                    .map((person) => person.name),
            );

    async function start() {
        setStarting(true);
        setStartError(null);

        try {
            if (await startWorkflow({ id: workflow.id, subject: `“${workflow.name}”` })) {
                router.visit("/documents");
            }
        } catch (caught) {
            setStartError(
                caught instanceof Error ? caught.message : "Could not start the workflow.",
            );
        } finally {
            setStarting(false);
        }
    }

    function returnToDocuments() {
        if (dirty && !window.confirm("You have unsaved placement changes. Leave anyway?")) return;

        router.visit(running ? `/workflows/${workflow.id}/approvals` : "/documents");
    }

    return (
        <Stack gap="md">
            <Group justify="space-between" align="flex-start" wrap="nowrap" gap="sm">
                <Group gap="sm" align="flex-start" wrap="nowrap" style={{ minWidth: 0 }}>
                    <ThemeIcon variant="light" size="xl" radius="md" visibleFrom="sm">
                        <IconFileText size={20} />
                    </ThemeIcon>
                    <Box style={{ minWidth: 0 }}>
                        <Title order={2} fz={{ base: "h3", sm: "h2" }}>
                            Place signature fields
                        </Title>
                        <Text size="sm" c="dimmed" lineClamp={1}>
                            {workflow.name} · {document.original_filename}
                        </Text>
                        <DocumentId id={document.id} />
                    </Box>
                </Group>
                <Badge color={dirty ? "yellow" : "green"} variant="light" style={{ flexShrink: 0 }}>
                    {dirty ? "Unsaved changes" : "Saved"}
                </Badge>
            </Group>

            <Paper withBorder radius="sm" p="sm">
                <Group justify="space-between" align="center" gap="xs">
                    <Group gap="xs" wrap="nowrap" style={{ flex: "1 1 320px", minWidth: 0 }}>
                        <ThemeIcon variant="light" size="lg" style={{ flexShrink: 0 }}>
                            <IconUsers size={17} />
                        </ThemeIcon>
                        <Box style={{ minWidth: 0 }}>
                            <Text size="sm" fw={600}>
                                Signature placement
                            </Text>
                            <Text size="xs" c="dimmed">
                                {touch
                                    ? "Choose who you're placing for, pick Place on page or Place on all pages, then tap the document. Use Select to move or resize boxes, and long-press for quick actions."
                                    : "Choose a signatory in the sidebar, then use Place on page for the current page or Place on all pages to repeat a box on every page. Select mode lets you move, resize and delete boxes. Right-click the document for quick actions, or remove all of a signatory's boxes from their row in the sidebar."}
                            </Text>
                        </Box>
                    </Group>
                    <Group gap="xs">
                        <Badge variant="light">
                            {assignedSignatories.length}/{signatories.length} people
                        </Badge>
                        <Badge
                            variant="light"
                            color={completedLevels.length === levels.length ? "teal" : "gray"}
                        >
                            {completedLevels.length}/{levels.length} levels
                        </Badge>
                    </Group>
                </Group>
            </Paper>

            <Box
                style={{
                    display: "flex",
                    flexDirection: sideBySide ? "row" : "column",
                    alignItems: sideBySide ? "flex-start" : "stretch",
                    gap: sideBySide ? 16 : 12,
                }}
            >
                <SignatureWorkflowSidebar
                    layout={sideBySide ? "side" : "stacked"}
                    width={sidebarWidth}
                    levels={levels}
                    signatories={signatories}
                    fields={fields}
                    selectedSignatory={selectedSignatory}
                    onSelectSignatory={setSelectedSignatory}
                    onRemoveSignatoryFields={(signatoryId) => {
                        const person = signatories.find((item) => item.id === signatoryId);
                        const count = fields.filter(
                            (field) => field.signatoryId === signatoryId,
                        ).length;
                        if (count === 0 || !person) return;
                        if (
                            !window.confirm(
                                `Remove all ${count} signature box${count === 1 ? "" : "es"} for ${person.name}?`,
                            )
                        )
                            return;
                        setFields((current) =>
                            current.filter((field) => field.signatoryId !== signatoryId),
                        );
                    }}
                />

                {sideBySide && (
                    <PaneDivider
                        width={sidebarWidth}
                        onResize={(width) => setSidebarWidth(clampSidebarWidth(width))}
                        onReset={() => setSidebarWidth(SIDEBAR_WIDTH.default)}
                    />
                )}

                <Box style={{ flex: 1, minWidth: 0 }}>
                    <Suspense
                        fallback={
                            <Center mih={360}>
                                <Loader size="sm" />
                            </Center>
                        }
                    >
                        <PdfSignaturePlacement
                            documentId={document.id}
                            filename={document.original_filename}
                            signatories={signatories.map(({ id, name }) => ({ id, name }))}
                            fields={fields}
                            onFieldsChange={setFields}
                            selectedSignatory={selectedSignatory}
                            onSelectedSignatoryChange={setSelectedSignatory}
                        />
                    </Suspense>
                </Box>
            </Box>

            {running && (
                <Alert color="orange" title="Saved boxes can't be changed">
                    This workflow is running, so only signatories added since it started can get
                    boxes here, and once you save a signatory's boxes they're final: they can't be
                    moved, resized or removed afterwards. Everyone else's boxes are shown faded and
                    stay where they are.
                </Alert>
            )}

            {!running && allPlacementComplete && (
                <Alert color="teal" title="All signatories have signature boxes">
                    Every person in the workflow has at least one signature box.
                </Alert>
            )}

            {startError && (
                <Alert color="red" title="Workflow not started">
                    {startError}
                </Alert>
            )}

            {saveError && (
                <Alert color="red" title="Placement not saved">
                    {saveError}
                </Alert>
            )}

            <Group justify="space-between" gap="sm">
                <Button
                    variant="default"
                    leftSection={<IconArrowLeft size={16} />}
                    onClick={returnToDocuments}
                >
                    {running ? "Back to approvals" : "Back to documents"}
                </Button>
                <Group gap="sm">
                    <Button
                        variant={dirty ? "filled" : "default"}
                        color="green"
                        leftSection={<IconCheck size={16} />}
                        disabled={!dirty}
                        loading={saving}
                        onClick={savePlacement}
                    >
                        {running ? "Save boxes for good" : "Save placement"}
                    </Button>
                    {!running && (
                        <Tooltip
                            label={startBlockedReason}
                            disabled={!startBlockedReason}
                            multiline
                            maw={260}
                        >
                            {/* A disabled button gets no pointer events, so the tooltip needs a wrapper. */}
                            <span>
                                <Button
                                    color="teal"
                                    leftSection={<IconPlayerPlay size={16} />}
                                    disabled={Boolean(startBlockedReason)}
                                    loading={starting}
                                    onClick={start}
                                >
                                    Start workflow
                                </Button>
                            </span>
                        </Tooltip>
                    )}
                </Group>
            </Group>
        </Stack>
    );
}

/** The draggable line between the sidebar and the document. Double-click restores the default. */
function PaneDivider({
    width,
    onResize,
    onReset,
}: {
    width: number;
    onResize: (width: number) => void;
    onReset: () => void;
}) {
    const drag = useRef<{ startX: number; startWidth: number } | null>(null);
    const [active, setActive] = useState(false);
    const [hovered, setHovered] = useState(false);

    function handlePointerDown(event: PointerEvent<HTMLDivElement>) {
        if (event.button !== 0) return;

        // Stops the drag from selecting text on the page.
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { startX: event.clientX, startWidth: width };
        setActive(true);
    }

    function handlePointerMove(event: PointerEvent<HTMLDivElement>) {
        if (!drag.current) return;

        onResize(drag.current.startWidth + event.clientX - drag.current.startX);
    }

    function handlePointerUp(event: PointerEvent<HTMLDivElement>) {
        if (event.currentTarget.hasPointerCapture(event.pointerId)) {
            event.currentTarget.releasePointerCapture(event.pointerId);
        }
        drag.current = null;
        setActive(false);
    }

    function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
        const step = event.shiftKey ? 64 : 16;

        if (event.key === "ArrowLeft") onResize(width - step);
        else if (event.key === "ArrowRight") onResize(width + step);
        else if (event.key === "Home") onResize(SIDEBAR_WIDTH.min);
        else if (event.key === "End") onResize(SIDEBAR_WIDTH.max);
        else return;

        event.preventDefault();
    }

    const highlighted = active || hovered;

    return (
        // biome-ignore lint/a11y/useSemanticElements: an <hr> can't take focus or be dragged.
        <div
            role="separator"
            aria-orientation="vertical"
            aria-label="Resize sidebar"
            aria-valuenow={width}
            aria-valuemin={SIDEBAR_WIDTH.min}
            aria-valuemax={SIDEBAR_WIDTH.max}
            tabIndex={0}
            title="Drag to resize. Double-click to reset."
            onPointerDown={handlePointerDown}
            onPointerMove={handlePointerMove}
            onPointerUp={handlePointerUp}
            onPointerCancel={handlePointerUp}
            onPointerEnter={() => setHovered(true)}
            onPointerLeave={() => setHovered(false)}
            onDoubleClick={onReset}
            onKeyDown={handleKeyDown}
            style={{
                alignSelf: "stretch",
                flexShrink: 0,
                width: 12,
                // Pulls the divider into the gap so it sits midway between the panes.
                margin: "0 -8px",
                display: "flex",
                justifyContent: "center",
                cursor: "col-resize",
                touchAction: "none",
                outlineOffset: -2,
            }}
        >
            <div
                style={{
                    width: highlighted ? 3 : 1,
                    borderRadius: 2,
                    background: highlighted
                        ? "var(--mantine-primary-color-filled)"
                        : "var(--mantine-color-default-border)",
                    transition: "width 120ms ease, background-color 120ms ease",
                }}
            />
        </div>
    );
}
