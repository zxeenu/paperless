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
    Splitter,
    Stack,
    Text,
    ThemeIcon,
    Title,
    Tooltip,
} from "@mantine/core";
import { type UseSplitterReturnValue, useLocalStorage, useMediaQuery } from "@mantine/hooks";
import {
    IconArrowLeft,
    IconCheck,
    IconFileText,
    IconLayoutSidebarLeftCollapse,
    IconLayoutSidebarLeftExpand,
    IconPlayerPlay,
    IconUsers,
} from "@tabler/icons-react";
import { lazy, Suspense, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import DocumentId from "@/components/DocumentId";
import type {
    WorkflowLevel,
    WorkflowSignatory,
} from "@/components/ElectronicSignatureWorkflowBuilder";
import type { SignatureField } from "@/components/PdfSignaturePlacement";
import SignatureWorkflowSidebar from "@/components/SignatureWorkflowSidebar";
import { api } from "@/lib/api";
import { confirm } from "@/lib/confirm";
import { paneSplitterStyles } from "@/lib/splitter";
import { url } from "@/lib/url";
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
    const { t } = useTranslation("workflows");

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
    const [sidebarHidden, setSidebarHidden] = useLocalStorage({
        key: "signature-placement.sidebar-hidden",
        defaultValue: false,
        getInitialValueInEffect: false,
    });
    const splitter = useRef<UseSplitterReturnValue | null>(null);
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
            setSaveError(t("signaturePlacement.placeAtLeastOne"));
            return;
        }

        confirm({
            title: t("signaturePlacement.saveTheseBoxesFor"),
            children: (
                <Stack gap="xs">
                    <Text size="sm">
                        {t("signaturePlacement.savingFor", { names: placing.join(", ") })}
                    </Text>
                    <Text size="sm">{t("signaturePlacement.thisWorkflowIsRunning")}</Text>
                </Stack>
            ),
            labels: {
                confirm: t("signaturePlacement.saveForGood"),
                cancel: t("signaturePlacement.keepEditing"),
            },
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
                throw new Error(error?.message ?? t("signaturePlacement.couldNotSaveThe"));
            }

            setFieldsState(toSignatureFields(data.fields));
            setDirty(false);
            if (running)
                router.visit(
                    url.GET("/workflows/{document_workflow}/approvals", {
                        params: { path: { document_workflow: workflow.id } },
                    }),
                );
        } catch (caught) {
            setSaveError(
                caught instanceof Error ? caught.message : t("signaturePlacement.couldNotSaveThe"),
            );
        } finally {
            setSaving(false);
        }
    }

    // The server checks what's saved, so unsaved boxes have to be saved first.
    const startBlockedReason = dirty
        ? t("signaturePlacement.saveYourPlacementBefore")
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
            await startWorkflow({ id: workflow.id, subject: `“${workflow.name}”` });
        } catch (caught) {
            setStartError(
                caught instanceof Error ? caught.message : t("signaturePlacement.couldNotStartThe"),
            );
        } finally {
            setStarting(false);
        }
    }

    function returnToDocuments() {
        if (dirty && !window.confirm(t("signaturePlacement.youHaveUnsavedPlacement"))) return;

        router.visit(
            running
                ? url.GET("/workflows/{document_workflow}/approvals", {
                      params: { path: { document_workflow: workflow.id } },
                  })
                : url.GET("/documents"),
        );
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
                            {t("signaturePlacement.placeSignatureFields")}
                        </Title>
                        <Text size="sm" c="dimmed" lineClamp={1}>
                            {workflow.name} · {document.original_filename}
                        </Text>
                        <DocumentId id={document.id} />
                    </Box>
                </Group>
                <Badge color={dirty ? "yellow" : "green"} variant="light" style={{ flexShrink: 0 }}>
                    {dirty ? t("signaturePlacement.unsavedChanges") : t("signaturePlacement.saved")}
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
                                {t("signaturePlacement.signaturePlacement")}
                            </Text>
                            <Text size="xs" c="dimmed" maw={760}>
                                {touch
                                    ? t("signaturePlacement.chooseWhoYouRe")
                                    : t("signaturePlacement.chooseASignatoryIn")}
                            </Text>
                        </Box>
                    </Group>
                    <Group gap="xs">
                        {sideBySide && (
                            <Button
                                size="xs"
                                variant="default"
                                leftSection={
                                    sidebarHidden ? (
                                        <IconLayoutSidebarLeftExpand size={16} />
                                    ) : (
                                        <IconLayoutSidebarLeftCollapse size={16} />
                                    )
                                }
                                onClick={() => splitter.current?.toggleCollapse(0)}
                            >
                                {sidebarHidden
                                    ? t("signaturePlacement.showSidebar")
                                    : t("signaturePlacement.hideSidebar")}
                            </Button>
                        )}
                        <Badge variant="light">
                            {t("signaturePlacement.people", {
                                length: assignedSignatories.length,
                                length2: signatories.length,
                            })}
                        </Badge>
                        <Badge
                            variant="light"
                            color={completedLevels.length === levels.length ? "teal" : "gray"}
                        >
                            {t("signaturePlacement.levels", {
                                length: completedLevels.length,
                                length2: levels.length,
                            })}
                        </Badge>
                    </Group>
                </Group>
            </Paper>

            {sideBySide ? (
                <Splitter
                    splitterRef={splitter}
                    lineSize={16}
                    styles={paneSplitterStyles}
                    step="16px"
                    shiftStep="64px"
                    getHandleProps={() => ({
                        "aria-label": t("signaturePlacement.resizeSidebar"),
                        title: t("signaturePlacement.dragToResizeDouble"),
                    })}
                    onResizeEnd={(_, sizes) => {
                        const width = Number.parseFloat(String(sizes[0]));
                        if (width > 0) setSidebarWidth(clampSidebarWidth(width));
                    }}
                    onCollapseChange={(index, collapsed) => {
                        if (index === 0) setSidebarHidden(collapsed);
                    }}
                >
                    <Splitter.Pane
                        defaultSize={sidebarHidden ? "0px" : `${sidebarWidth}px`}
                        min={`${SIDEBAR_WIDTH.min}px`}
                        max={`${SIDEBAR_WIDTH.max}px`}
                        collapsible
                        collapseThreshold="180px"
                    >
                        {!sidebarHidden && (
                            <SignatureWorkflowSidebar
                                layout={sideBySide ? "side" : "stacked"}
                                levels={levels}
                                signatories={signatories}
                                fields={fields}
                                selectedSignatory={selectedSignatory}
                                onSelectSignatory={setSelectedSignatory}
                                onRemoveSignatoryFields={(signatoryId) => {
                                    const person = signatories.find(
                                        (item) => item.id === signatoryId,
                                    );
                                    const count = fields.filter(
                                        (field) => field.signatoryId === signatoryId,
                                    ).length;
                                    if (count === 0 || !person) return;
                                    if (
                                        !window.confirm(
                                            t("signaturePlacement.removeAllBoxes", {
                                                count,
                                                name: person.name,
                                            }),
                                        )
                                    )
                                        return;
                                    setFields((current) =>
                                        current.filter(
                                            (field) => field.signatoryId !== signatoryId,
                                        ),
                                    );
                                }}
                            />
                        )}
                    </Splitter.Pane>
                    <Splitter.Pane defaultSize={1}>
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
                    </Splitter.Pane>
                </Splitter>
            ) : (
                <Stack gap={12}>
                    <SignatureWorkflowSidebar
                        layout={sideBySide ? "side" : "stacked"}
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
                                    t("signaturePlacement.removeAllBoxes", {
                                        count,
                                        name: person.name,
                                    }),
                                )
                            )
                                return;
                            setFields((current) =>
                                current.filter((field) => field.signatoryId !== signatoryId),
                            );
                        }}
                    />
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
                </Stack>
            )}

            {running && (
                <Alert color="orange" title={t("signaturePlacement.savedBoxesCanT")}>
                    {t("signaturePlacement.thisWorkflowIsRunning2")}
                </Alert>
            )}

            {!running && allPlacementComplete && (
                <Alert color="teal" title={t("signaturePlacement.allSignatoriesHaveSignature")}>
                    {t("signaturePlacement.everyPersonInThe")}
                </Alert>
            )}

            {startError && (
                <Alert color="red" title={t("signaturePlacement.workflowNotStarted")}>
                    {startError}
                </Alert>
            )}

            {saveError && (
                <Alert color="red" title={t("signaturePlacement.placementNotSaved")}>
                    {saveError}
                </Alert>
            )}

            <Group justify="space-between" gap="sm">
                <Button
                    variant="default"
                    leftSection={<IconArrowLeft size={16} />}
                    onClick={returnToDocuments}
                >
                    {running
                        ? t("signaturePlacement.backToApprovals")
                        : t("signaturePlacement.backToDocuments")}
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
                        {running
                            ? t("signaturePlacement.saveBoxesForGood")
                            : t("signaturePlacement.savePlacement")}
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
                                    {t("signaturePlacement.startWorkflow")}
                                </Button>
                            </span>
                        </Tooltip>
                    )}
                </Group>
            </Group>
        </Stack>
    );
}
