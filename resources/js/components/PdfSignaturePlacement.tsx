import {
    ActionIcon,
    Alert,
    Badge,
    Box,
    Checkbox,
    Group,
    Menu,
    Paper,
    SegmentedControl,
    Select,
    Skeleton,
    Stack,
    Text,
    Toolbar,
    Tooltip,
} from "@mantine/core";
import { useDebouncedValue, useMediaQuery } from "@mantine/hooks";
import {
    IconAlertCircle,
    IconAsterisk,
    IconChevronLeft,
    IconChevronRight,
    IconFileText,
    IconForms,
    IconLayoutSidebarLeftCollapse,
    IconLayoutSidebarLeftExpand,
    IconMinus,
    IconPlus,
    IconPointer,
    IconResize,
    IconSquarePlus,
    IconStack2,
    IconTrash,
} from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import type Konva from "konva";
import type { PDFDocumentProxy } from "pdfjs-dist";
import * as pdfjs from "pdfjs-dist";
import pdfWorkerUrl from "pdfjs-dist/build/pdf.worker.min?url";
import type { RenderTask } from "pdfjs-dist/types/src/display/api";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
    Group as KonvaGroup,
    Image as KonvaImage,
    Text as KonvaText,
    Layer,
    Rect,
    Stage,
    Transformer,
} from "react-konva";
import { ActionMenuItems, type ActionSection } from "@/components/ActionMenu";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import i18n from "@/i18n";
import { documentFileUrl } from "@/lib/documents";
import type { components } from "@/types/api";

pdfjs.GlobalWorkerOptions.workerSrc = pdfWorkerUrl;

export interface PlacementSignatory {
    id: string;
    name: string;
}

export interface SignatureField {
    id: string;
    signatoryId: string;
    page: number;
    x: number;
    y: number;
    width: number;
    height: number;
    rotation: number;
    /** What fills it: the signature, the day it's signed, or text the signatory types. */
    type: BoxType;
    /** Whether a text box must be filled in to approve. */
    required: boolean;
    /** Shown for context but can't be selected, moved or removed. */
    locked?: boolean;
    /** Whose box it is, for a box whose signatory isn't among those offered. */
    label?: string;
}

interface PdfSignaturePlacementProps {
    documentId: string | number;
    signatories: PlacementSignatory[];
    fields: SignatureField[];
    onFieldsChange: (fields: SignatureField[]) => void;
    selectedSignatory: string | null;
    onSelectedSignatoryChange: (id: string | null) => void;
    /** Brings the list of signatories into view, to choose someone else. */
    onFindSignatory?: () => void;
    /** Whether the signatories beside the editor are hidden, when they can be. */
    signatoriesHidden?: boolean;
    /** Hides or shows the signatories beside the editor; without it there's no such button. */
    onToggleSignatories?: () => void;
}

export type BoxType = components["schemas"]["WorkflowFieldType"];

/**
 * The kinds of box a creator places; initials boxes are signature boxes too. A date box prints
 * the day it's signed in the organization's timezone, or in UTC.
 */
function boxTypes(organizationZone: string): { value: BoxType; label: string; noun: string }[] {
    return [
        {
            value: "signature",
            label: i18n.t("workflows:pdfSignaturePlacement.signature"),
            noun: i18n.t("workflows:pdfSignaturePlacement.signatureBox"),
        },
        {
            value: "date",
            label: i18n.t("workflows:pdfSignaturePlacement.dateSigned", { organizationZone }),
            noun: i18n.t("workflows:pdfSignaturePlacement.dateBox"),
        },
        {
            value: "date_utc",
            label: i18n.t("workflows:pdfSignaturePlacement.dateSignedUtc"),
            noun: i18n.t("workflows:pdfSignaturePlacement.utcDateBox"),
        },
        {
            value: "text",
            label: i18n.t("workflows:pdfSignaturePlacement.text"),
            noun: i18n.t("workflows:pdfSignaturePlacement.textBox"),
        },
    ];
}

type PageDimensions = {
    width: number;
    height: number;
};

type CursorMode = "select" | "add" | "add-all";

type BoxSize = {
    width: number;
    height: number;
};

// Fractions of the page, like the fields themselves.
const BOX_SIZES = {
    small: { width: 0.2, height: 0.065 },
    medium: { width: 0.28, height: 0.09 },
    large: { width: 0.36, height: 0.115 },
} satisfies Record<string, BoxSize>;

type BoxSizeName = keyof typeof BOX_SIZES;

const BOX_SIZE_OPTIONS: { value: BoxSizeName; label: string }[] = [
    { value: "small", label: i18n.t("workflows:pdfSignaturePlacement.small") },
    { value: "medium", label: i18n.t("workflows:pdfSignaturePlacement.medium") },
    { value: "large", label: i18n.t("workflows:pdfSignaturePlacement.large") },
];

const CURSOR_MODES: {
    value: CursorMode;
    label: string;
    /** The label on a phone's toolbar. */
    short: string;
    icon: typeof IconPointer;
}[] = [
    {
        value: "select",
        label: i18n.t("workflows:pdfSignaturePlacement.select"),
        short: i18n.t("workflows:pdfSignaturePlacement.select"),
        icon: IconPointer,
    },
    {
        value: "add",
        label: i18n.t("workflows:pdfSignaturePlacement.placeOnPage"),
        short: i18n.t("workflows:pdfSignaturePlacement.thisPage"),
        icon: IconSquarePlus,
    },
    {
        value: "add-all",
        label: i18n.t("workflows:pdfSignaturePlacement.placeOnAllPages"),
        short: i18n.t("workflows:pdfSignaturePlacement.everyPage"),
        icon: IconStack2,
    },
];

// The colours boxes are drawn in on the page, repeated beside whose box the toolbar names.
const PLACING_COLOR = "#2f9e44";
const SELECTED_COLOR = "#e03131";

type ContextMenuState = {
    x: number;
    y: number;
    fieldId: string | null;
};

// A touch that travels further than this is a scroll or a drag, not a tap.
const TAP_SLOP_PX = 10;
const LONG_PRESS_MS = 500;

type TouchGesture = {
    clientX: number;
    clientY: number;
    position: { x: number; y: number };
    onEmptyPage: boolean;
    longPressed: boolean;
    timer: number;
};

/** What was right-clicked: a box, or an empty point on the page. */
type CanvasTarget = {
    x: number;
    y: number;
    field: SignatureField | null;
};

export default function PdfSignaturePlacement({
    documentId,
    signatories,
    fields,
    onFieldsChange,
    selectedSignatory,
    onSelectedSignatoryChange,
    onFindSignatory,
    signatoriesHidden = false,
    onToggleSignatories,
}: PdfSignaturePlacementProps) {
    const { t } = useTranslation("workflows");

    const [pdf, setPdf] = useState<PDFDocumentProxy | null>(null);
    const [pageNumber, setPageNumber] = useState(1);
    const [pageDimensions, setPageDimensions] = useState<PageDimensions | null>(null);
    const [pageCanvas, setPageCanvas] = useState<HTMLCanvasElement | null>(null);
    const [rendering, setRendering] = useState(false);
    const [renderError, setRenderError] = useState<string | null>(null);
    const [zoom, setZoom] = useState(1);
    const [selectedFieldId, setSelectedFieldId] = useState<string | null>(null);
    const [cursorMode, setCursorMode] = useState<CursorMode>("add");
    const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
    const [newBoxSize, setNewBoxSize] = useState<BoxSizeName>("medium");
    const [newBoxType, setNewBoxType] = useState<BoxType>("signature");
    const { organization_timezone: organizationZone } = useSharedPageProps();
    const BOX_TYPES = boxTypes(organizationZone ?? "UTC");
    const boxType = (type: BoxType) =>
        BOX_TYPES.find((option) => option.value === type) ?? BOX_TYPES[0];
    /** What a placed box says it is, under its signatory's name. */
    const boxCaption = (field: SignatureField) => {
        if (field.type !== "text") return boxType(field.type).label;
        return field.required ? "Text" : "Text (optional)";
    };
    // Choosing someone else starts again with a signature box, the one everybody needs.
    const [newBoxTypeFor, setNewBoxTypeFor] = useState(selectedSignatory);
    if (newBoxTypeFor !== selectedSignatory) {
        setNewBoxTypeFor(selectedSignatory);
        setNewBoxType("signature");
    }
    const newBox = BOX_SIZES[newBoxSize];
    const [pointerPosition, setPointerPosition] = useState<{ x: number; y: number } | null>(null);
    const [containerWidth, setContainerWidth] = useState(640);
    // While the panes are resized the current bitmap is stretched; the sharp re-render waits
    // until the width settles.
    const [renderWidth] = useDebouncedValue(containerWidth, 200);
    const renderedPage = useRef<{ pdf: PDFDocumentProxy; pageNumber: number } | null>(null);

    const containerRef = useRef<HTMLDivElement>(null);
    const transformerRef = useRef<Konva.Transformer>(null);
    const touchGesture = useRef<TouchGesture | null>(null);

    const touch = useMediaQuery("(pointer: coarse)", false);
    const narrow = useMediaQuery("(max-width: 48em)", false);
    // Room left beside the page; wide screens keep space for a scrollbar.
    const pageGutter = narrow ? 4 : 32;

    const pdfQuery = useQuery({
        queryKey: ["document-pdf", documentId],
        queryFn: async ({ signal }) => {
            const response = await fetch(documentFileUrl(String(documentId)), { signal });

            if (!response.ok) {
                throw new Error(t("pdfSignaturePlacement.unableToDownloadThe"));
            }

            return response.arrayBuffer();
        },
        staleTime: Infinity,
        retry: 1,
    });

    const preparationError = pdfQuery.error;

    const error =
        renderError ??
        (preparationError instanceof Error
            ? preparationError.message
            : preparationError
              ? t("pdfSignaturePlacement.theDocumentCouldNot")
              : null);

    const documentReady = pdf !== null;
    const preparingDocument = !documentReady && !error;

    const currentFields = useMemo(
        () => fields.filter((field) => field.page === pageNumber),
        [fields, pageNumber],
    );

    const selectedField = fields.find((field) => field.id === selectedFieldId);

    const selectedSignatoryDetails = signatories.find(
        (signatory) => signatory.id === selectedSignatory,
    );

    useEffect(() => {
        const element = containerRef.current;
        if (!element) return;

        const observer = new ResizeObserver((entries) => {
            const width = entries[0]?.contentRect.width;
            if (width) setContainerWidth(width);
        });

        observer.observe(element);

        return () => observer.disconnect();
    }, []);

    useEffect(() => {
        const pdfData = pdfQuery.data;

        setPdf(null);
        setPageCanvas(null);
        setPageDimensions(null);
        setPageNumber(1);
        setRenderError(null);

        if (!pdfData) return;

        let cancelled = false;

        const loadingTask = pdfjs.getDocument({
            data: new Uint8Array(pdfData.slice(0)),
        });

        loadingTask.promise
            .then((loadedPdf) => {
                if (cancelled) return;

                setPdf(loadedPdf);
                setRenderError(null);
            })
            .catch((loadError: unknown) => {
                if (cancelled) return;

                setRenderError(
                    loadError instanceof Error
                        ? loadError.message
                        : t("pdfSignaturePlacement.thePdfCouldNot"),
                );
            });

        return () => {
            cancelled = true;
            void loadingTask.destroy();
        };
    }, [pdfQuery.data, t]);

    useEffect(() => {
        let cancelled = false;
        let renderTask: RenderTask | null = null;

        async function renderPage() {
            if (!pdf) return;

            // A new page starts from a placeholder; the same page at another size keeps
            // showing the old image until the new one is ready.
            const samePage =
                renderedPage.current?.pdf === pdf && renderedPage.current.pageNumber === pageNumber;

            if (!samePage) {
                setRendering(true);
                setPageCanvas(null);
            }
            setRenderError(null);

            try {
                const page = await pdf.getPage(pageNumber);
                if (cancelled) return;

                const baseViewport = page.getViewport({ scale: 1 });
                const availableWidth = Math.max(260, renderWidth - pageGutter);
                const fitScale = Math.min(availableWidth / baseViewport.width, 1.25);
                const displayScale = fitScale * zoom;
                const outputScale = Math.max(1.5, window.devicePixelRatio || 1);
                const viewport = page.getViewport({ scale: displayScale * outputScale });

                const canvas = window.document.createElement("canvas");
                canvas.width = Math.ceil(viewport.width);
                canvas.height = Math.ceil(viewport.height);

                const context = canvas.getContext("2d");
                if (!context) {
                    throw new Error(t("pdfSignaturePlacement.unableToCreateThe"));
                }

                renderTask = page.render({
                    canvas,
                    canvasContext: context,
                    viewport,
                });

                await renderTask.promise;
                if (cancelled) return;

                setPageDimensions({
                    width: baseViewport.width,
                    height: baseViewport.height,
                });
                setPageCanvas(canvas);
                renderedPage.current = { pdf, pageNumber };
            } catch (pageError) {
                if (
                    !cancelled &&
                    !(
                        pageError instanceof Error &&
                        pageError.name === "RenderingCancelledException"
                    )
                ) {
                    setRenderError(
                        pageError instanceof Error
                            ? pageError.message
                            : t("pdfSignaturePlacement.unableToRenderThis"),
                    );
                }
            } finally {
                if (!cancelled) setRendering(false);
            }
        }

        void renderPage();

        return () => {
            cancelled = true;
            renderTask?.cancel();
        };
    }, [pdf, pageNumber, zoom, renderWidth, pageGutter, t]);

    useEffect(() => {
        const transformer = transformerRef.current;
        const stage = transformer?.getStage();

        if (!transformer || !stage) return;

        if (!selectedFieldId) {
            transformer.nodes([]);
        } else {
            const node = stage.findOne(`#${selectedFieldId}`);
            transformer.nodes(node ? [node] : []);
        }

        transformer.getLayer()?.batchDraw();
    }, [selectedFieldId]);

    const pageWidth = pageDimensions ? Math.min(containerWidth - pageGutter, 760) * zoom : 0;

    const pageHeight =
        pageDimensions && pageWidth
            ? pageWidth * (pageDimensions.height / pageDimensions.width)
            : 0;

    const skeletonPageWidth = Math.min(containerWidth - pageGutter, 760);
    const skeletonPageHeight = skeletonPageWidth * Math.SQRT2;

    const addFieldAt = useCallback(
        (position: { x: number; y: number }, allPages: boolean) => {
            if (!selectedSignatory || !pageDimensions || !pageWidth || !pageHeight) return;

            const { width, height } = newBox;

            const x = Math.max(
                0,
                Math.min(1 - width, (position.x - (width * pageWidth) / 2) / pageWidth),
            );

            const y = Math.max(
                0,
                Math.min(1 - height, (position.y - (height * pageHeight) / 2) / pageHeight),
            );

            const pages = allPages
                ? Array.from({ length: pdf?.numPages ?? 0 }, (_, index) => index + 1)
                : [pageNumber];

            const newFields: SignatureField[] = pages.map((page) => ({
                id: `signature-field-${crypto.randomUUID()}`,
                signatoryId: selectedSignatory,
                page,
                x,
                y,
                width,
                height,
                rotation: 0,
                type: newBoxType,
                required: true,
            }));

            onFieldsChange([...fields, ...newFields]);

            setSelectedFieldId(newFields.find((field) => field.page === pageNumber)?.id ?? null);
        },
        [
            fields,
            newBox,
            newBoxType,
            onFieldsChange,
            pageDimensions,
            pageHeight,
            pageNumber,
            pageWidth,
            pdf?.numPages,
            selectedSignatory,
        ],
    );

    const handleStagePointerMove = useCallback(
        (event: Konva.KonvaEventObject<MouseEvent>) => {
            if (cursorMode === "select") return;

            const stage = event.target.getStage();
            const position = stage?.getPointerPosition();

            setPointerPosition(position ?? null);
        },
        [cursorMode],
    );

    const handleStagePointerLeave = useCallback(() => {
        setPointerPosition(null);
    }, []);

    const deleteSelectedField = useCallback(() => {
        if (!selectedFieldId) return;

        onFieldsChange(fields.filter((field) => field.id !== selectedFieldId));
        setSelectedFieldId(null);
    }, [fields, onFieldsChange, selectedFieldId]);

    useEffect(() => {
        function handleKeyDown(event: KeyboardEvent) {
            if (cursorMode !== "select" || !selectedFieldId) return;

            if (event.key !== "Delete" && event.key !== "Backspace") return;

            const target = event.target;

            if (
                target instanceof HTMLElement &&
                (target.isContentEditable ||
                    ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName))
            ) {
                return;
            }

            event.preventDefault();
            deleteSelectedField();
        }

        window.addEventListener("keydown", handleKeyDown);

        return () => window.removeEventListener("keydown", handleKeyDown);
    }, [cursorMode, deleteSelectedField, selectedFieldId]);

    useEffect(() => {
        if (cursorMode !== "select") setSelectedFieldId(null);
        setPointerPosition(null);
    }, [cursorMode]);

    const updateField = useCallback(
        (id: string, updates: Partial<SignatureField>) => {
            onFieldsChange(
                fields.map((field) => (field.id === id ? { ...field, ...updates } : field)),
            );
        },
        [fields, onFieldsChange],
    );

    function resizeField(id: string, size: BoxSize) {
        const field = fields.find((item) => item.id === id);
        if (!field) return;

        // Resize around the box's centre so it stays where the user put it.
        const centerX = field.x + field.width / 2;
        const centerY = field.y + field.height / 2;

        updateField(id, {
            width: size.width,
            height: size.height,
            x: Math.max(0, Math.min(1 - size.width, centerX - size.width / 2)),
            y: Math.max(0, Math.min(1 - size.height, centerY - size.height / 2)),
        });
    }

    // A box's rectangle and label sit inside its group, which carries the field's id.
    function fieldIdAt(node: Konva.Node) {
        return (
            [node.id(), node.getParent()?.id()].find(
                (id) => id && fields.some((field) => field.id === id),
            ) ?? null
        );
    }

    function openContextMenu(event: Konva.KonvaEventObject<PointerEvent>) {
        event.evt.preventDefault();

        const position = event.target.getStage()?.getPointerPosition();
        if (position) openContextMenuAt(position, fieldIdAt(event.target));
    }

    function openContextMenuAt(position: { x: number; y: number }, pointed: string | null) {
        const fieldId = fields.some((item) => item.id === pointed && !item.locked) ? pointed : null;
        if (fieldId) {
            const field = fields.find((item) => item.id === fieldId);

            setCursorMode("select");
            setSelectedFieldId(fieldId);
            if (field) onSelectedSignatoryChange(field.signatoryId);
        }

        setContextMenu({ x: position.x, y: position.y, fieldId });
    }

    function cancelTouchGesture() {
        if (touchGesture.current) window.clearTimeout(touchGesture.current.timer);
        touchGesture.current = null;
    }

    // Placing on touchstart would drop a box whenever someone starts scrolling the page, so
    // a box is placed only once the finger lifts without having moved. Holding still opens
    // the quick-actions menu, which touch screens can't reach by right-clicking.
    function handleTouchStart(event: Konva.KonvaEventObject<TouchEvent>) {
        cancelTouchGesture();

        const stage = event.target.getStage();
        const position = stage?.getPointerPosition();
        const finger = event.evt.touches[0];

        if (!stage || !position || !finger || event.evt.touches.length > 1) return;

        const fieldId = fieldIdAt(event.target);
        const gesture: TouchGesture = {
            clientX: finger.clientX,
            clientY: finger.clientY,
            position,
            onEmptyPage: event.target === stage,
            longPressed: false,
            timer: 0,
        };

        gesture.timer = window.setTimeout(() => {
            gesture.longPressed = true;
            openContextMenuAt(position, fieldId);
        }, LONG_PRESS_MS);

        touchGesture.current = gesture;
    }

    function handleTouchMove(event: Konva.KonvaEventObject<TouchEvent>) {
        const gesture = touchGesture.current;
        const finger = event.evt.touches[0];

        if (!gesture || !finger) return;

        if (
            Math.hypot(finger.clientX - gesture.clientX, finger.clientY - gesture.clientY) >
            TAP_SLOP_PX
        ) {
            cancelTouchGesture();
        }
    }

    function handleTouchEnd(event: Konva.KonvaEventObject<TouchEvent>) {
        const gesture = touchGesture.current;
        cancelTouchGesture();

        if (!gesture) return;

        // Stops the browser's follow-up mouse events, which would place a second box or close
        // the menu that was just opened.
        if (event.evt.cancelable) event.evt.preventDefault();

        if (gesture.longPressed || !gesture.onEmptyPage) return;

        if (cursorMode === "select") {
            setSelectedFieldId(null);
        } else {
            addFieldAt(gesture.position, cursorMode === "add-all");
        }
    }

    useEffect(
        () => () => {
            if (touchGesture.current) window.clearTimeout(touchGesture.current.timer);
        },
        [],
    );

    const contextTarget: CanvasTarget | null = contextMenu && {
        x: contextMenu.x,
        y: contextMenu.y,
        field: fields.find((field) => field.id === contextMenu.fieldId) ?? null,
    };

    const signatoryName = (id: string) =>
        signatories.find((signatory) => signatory.id === id)?.name ??
        i18n.t("workflows:pdfSignaturePlacement.signatory");

    const canvasActions: ActionSection<CanvasTarget>[] = [
        {
            label: (target) => (target.field ? signatoryName(target.field.signatoryId) : ""),
            hidden: (target) => target.field === null,
            actions: [
                ...BOX_SIZE_OPTIONS.map(({ value, label }) => ({
                    key: `resize-${value}`,
                    label: t("pdfSignaturePlacement.resizeTo", { size: label.toLowerCase() }),
                    icon: <IconResize size={15} />,
                    checked: (target: CanvasTarget) =>
                        target.field?.width === BOX_SIZES[value].width &&
                        target.field?.height === BOX_SIZES[value].height,
                    run: (target: CanvasTarget) => {
                        if (target.field) resizeField(target.field.id, BOX_SIZES[value]);
                    },
                })),
                ...BOX_TYPES.map(({ value, label }) => ({
                    key: `type-${value}`,
                    label: t("pdfSignaturePlacement.makeItABox", { kind: label.toLowerCase() }),
                    icon: <IconForms size={15} />,
                    checked: (target: CanvasTarget) => target.field?.type === value,
                    run: (target: CanvasTarget) => {
                        if (target.field) updateField(target.field.id, { type: value });
                    },
                })),
                {
                    key: "required",
                    label: t("pdfSignaturePlacement.mustBeFilledIn"),
                    icon: <IconAsterisk size={15} />,
                    hidden: (target: CanvasTarget) => target.field?.type !== "text",
                    checked: (target: CanvasTarget) => Boolean(target.field?.required),
                    run: (target: CanvasTarget) => {
                        if (target.field)
                            updateField(target.field.id, { required: !target.field.required });
                    },
                },
                {
                    key: "delete-box",
                    label: t("pdfSignaturePlacement.deleteBox"),
                    icon: <IconTrash size={15} />,
                    color: "red",
                    run: (target) => {
                        const field = target.field;
                        if (!field) return;

                        onFieldsChange(fields.filter((item) => item.id !== field.id));
                        setSelectedFieldId(null);
                    },
                },
            ],
        },
        {
            label: () =>
                selectedSignatoryDetails
                    ? t("pdfSignaturePlacement.placeFor", { name: selectedSignatoryDetails.name })
                    : t("pdfSignaturePlacement.placeA", { noun: boxType(newBoxType).noun }),
            hidden: (target) => target.field !== null,
            actions: [
                {
                    key: "add-here",
                    label: t("pdfSignaturePlacement.addBoxHere"),
                    icon: <IconSquarePlus size={15} />,
                    disabled: () =>
                        !selectedSignatoryDetails &&
                        t("pdfSignaturePlacement.chooseASignatoryFirst"),
                    run: (target) => addFieldAt(target, false),
                },
                {
                    key: "add-here-every-page",
                    label: t("pdfSignaturePlacement.addBoxHereOn"),
                    icon: <IconStack2 size={15} />,
                    disabled: () =>
                        !selectedSignatoryDetails &&
                        t("pdfSignaturePlacement.chooseASignatoryFirst"),
                    run: (target) => addFieldAt(target, true),
                },
            ],
        },
        {
            label: t("pdfSignaturePlacement.newBoxType"),
            hidden: (target) => target.field !== null,
            actions: BOX_TYPES.map(({ value, label }) => ({
                key: `new-type-${value}`,
                label,
                icon: <IconForms size={15} />,
                checked: () => newBoxType === value,
                run: () => setNewBoxType(value),
            })),
        },
        {
            label: t("pdfSignaturePlacement.newBoxSize"),
            hidden: (target) => target.field !== null,
            actions: BOX_SIZE_OPTIONS.map(({ value, label }) => ({
                key: `new-size-${value}`,
                label,
                icon: <IconResize size={15} />,
                checked: () => newBoxSize === value,
                run: () => setNewBoxSize(value),
            })),
        },
        {
            label: t("pdfSignaturePlacement.cursorMode"),
            actions: CURSOR_MODES.map(({ value, label, icon: Icon }) => ({
                key: `mode-${value}`,
                label,
                icon: <Icon size={15} />,
                checked: () => cursorMode === value,
                run: () => setCursorMode(value),
            })),
        },
    ];

    /** Who the toolbar names: whose box is placed next, or whose box is selected. */
    const target =
        cursorMode === "select"
            ? selectedField && {
                  color: SELECTED_COLOR,
                  label: t("pdfSignaturePlacement.selected", {
                      name:
                          signatories.find((item) => item.id === selectedField.signatoryId)?.name ??
                          selectedField.label ??
                          t("pdfSignaturePlacement.signatory"),
                      kind: boxType(selectedField.type).noun,
                  }),
              }
            : selectedSignatoryDetails
              ? {
                    color: PLACING_COLOR,
                    label: t("pdfSignaturePlacement.placingFor", {
                        name: selectedSignatoryDetails.name,
                    }),
                }
              : { color: null, label: t("pdfSignaturePlacement.chooseASignatoryFirst") };

    /** What each mode does, and how to use it with a mouse or by touch. */
    const modeHints: Record<CursorMode, string> = touch
        ? {
              select: t("pdfSignaturePlacement.selectModeTapA"),
              add: t("pdfSignaturePlacement.placeOnPageTap"),
              "add-all": t("pdfSignaturePlacement.placeOnAllPages2"),
          }
        : {
              select: t("pdfSignaturePlacement.selectModeClickA"),
              add: t("pdfSignaturePlacement.placeOnPageThe"),
              "add-all": t("pdfSignaturePlacement.placeOnAllPages3"),
          };

    const toolbar = documentReady ? (
        <>
            <Toolbar
                aria-label={t("pdfSignaturePlacement.tools")}
                radius="sm"
                // Stays in reach while the page scrolls, on a strip of the page's colour that
                // hides the document passing under it; a phone's screen is too small to give up.
                pos={narrow ? undefined : "sticky"}
                style={{
                    top: "calc(var(--app-shell-header-offset, 0rem) + var(--mantine-spacing-xs))",
                    zIndex: 3,
                    boxShadow:
                        "0 calc(-1 * var(--mantine-spacing-xs)) 0 var(--mantine-color-body), 0 0 0 4px var(--mantine-color-body)",
                }}
            >
                {onToggleSignatories && (
                    <Tooltip
                        label={
                            signatoriesHidden
                                ? t("pdfSignaturePlacement.showSignatories")
                                : t("pdfSignaturePlacement.hideSignatories")
                        }
                    >
                        <Toolbar.Toggle
                            onClick={onToggleSignatories}
                            aria-expanded={!signatoriesHidden}
                            aria-label={t("pdfSignaturePlacement.signatoriesBeside")}
                        >
                            {signatoriesHidden ? (
                                <IconLayoutSidebarLeftExpand size={16} />
                            ) : (
                                <IconLayoutSidebarLeftCollapse size={16} />
                            )}
                        </Toolbar.Toggle>
                    </Tooltip>
                )}

                {target && (
                    <Tooltip
                        label={t("pdfSignaturePlacement.showSignatories")}
                        disabled={!onFindSignatory}
                    >
                        <Toolbar.Toggle
                            autoWidth
                            onClick={onFindSignatory}
                            style={{ maxWidth: narrow ? "100%" : 320 }}
                        >
                            <Group gap={8} wrap="nowrap" miw={0}>
                                {target.color ? (
                                    <Box
                                        w={12}
                                        h={12}
                                        style={{
                                            flexShrink: 0,
                                            borderRadius: 3,
                                            border: `2px solid ${target.color}`,
                                            background: `color-mix(in srgb, ${target.color} 18%, transparent)`,
                                        }}
                                    />
                                ) : (
                                    <IconAlertCircle
                                        size={15}
                                        color="var(--mantine-color-orange-filled)"
                                        style={{ flexShrink: 0 }}
                                    />
                                )}
                                <Text size="sm" fw={600} truncate>
                                    {target.label}
                                </Text>
                            </Group>
                        </Toolbar.Toggle>
                    </Tooltip>
                )}

                <Toolbar.ToggleGroup
                    type="single"
                    value={cursorMode}
                    onChange={(value) => value && setCursorMode(value as CursorMode)}
                    aria-label={t("pdfSignaturePlacement.cursorMode")}
                >
                    {CURSOR_MODES.map(({ value, label, short, icon: Icon }) => (
                        <Tooltip
                            key={value}
                            label={modeHints[value]}
                            disabled={touch}
                            multiline
                            maw={300}
                            openDelay={300}
                        >
                            <Toolbar.ToggleItem
                                value={value}
                                autoWidth
                                aria-label={narrow ? label : undefined}
                            >
                                <Group gap={6} wrap="nowrap">
                                    <Icon size={15} />
                                    {narrow ? short : label}
                                </Group>
                            </Toolbar.ToggleItem>
                        </Tooltip>
                    ))}
                </Toolbar.ToggleGroup>

                {cursorMode !== "select" && (
                    <Select
                        size="xs"
                        aria-label={t("pdfSignaturePlacement.newBoxType")}
                        data={BOX_TYPES.map(({ value, label }) => ({ value, label }))}
                        value={newBoxType}
                        onChange={(value) => value && setNewBoxType(value as BoxType)}
                        allowDeselect={false}
                        w={150}
                    />
                )}

                {cursorMode === "select" && selectedField && (
                    <>
                        <Select
                            size="xs"
                            aria-label={t("pdfSignaturePlacement.boxType")}
                            data={BOX_TYPES.map(({ value, label }) => ({ value, label }))}
                            value={selectedField.type}
                            onChange={(value) =>
                                value && updateField(selectedField.id, { type: value as BoxType })
                            }
                            allowDeselect={false}
                            w={150}
                        />
                        {selectedField.type === "text" && (
                            <Checkbox
                                size="xs"
                                label={t("pdfSignaturePlacement.mustBeFilledIn")}
                                checked={selectedField.required}
                                onChange={(event) =>
                                    updateField(selectedField.id, {
                                        required: event.currentTarget.checked,
                                    })
                                }
                            />
                        )}
                        <Toolbar.Toggle
                            autoWidth
                            onClick={deleteSelectedField}
                            c="red"
                            disabled={selectedField.locked}
                        >
                            <Group gap={6} wrap="nowrap">
                                <IconTrash size={15} />
                                {t("pdfSignaturePlacement.deleteBox")}
                            </Group>
                        </Toolbar.Toggle>
                    </>
                )}

                <Group gap={4} wrap="nowrap" ms="auto">
                    <Toolbar.Toggle
                        aria-label={t("pdfSignaturePlacement.zoomOut")}
                        disabled={zoom <= 0.6}
                        onClick={() => setZoom((value) => Math.max(0.6, value - 0.1))}
                    >
                        <IconMinus size={15} />
                    </Toolbar.Toggle>
                    <Text size="xs" c="dimmed" w={38} ta="center">
                        {Math.round(zoom * 100)}%
                    </Text>
                    <Toolbar.Toggle
                        aria-label={t("pdfSignaturePlacement.zoomIn")}
                        disabled={zoom >= 1.8}
                        onClick={() => setZoom((value) => Math.min(1.8, value + 0.1))}
                    >
                        <IconPlus size={15} />
                    </Toolbar.Toggle>

                    <Toolbar.Divider />

                    <Toolbar.Toggle
                        aria-label={t("pdfSignaturePlacement.previousPage")}
                        disabled={pageNumber <= 1}
                        onClick={() => setPageNumber((value) => Math.max(1, value - 1))}
                    >
                        <IconChevronLeft size={16} />
                    </Toolbar.Toggle>
                    <Text size="xs" c="dimmed" style={{ whiteSpace: "nowrap" }}>
                        {t(
                            narrow
                                ? "pdfSignaturePlacement.pageOfShort"
                                : "pdfSignaturePlacement.pageOf",
                            { page: pageNumber, total: pdf.numPages },
                        )}
                    </Text>
                    <Toolbar.Toggle
                        aria-label={t("pdfSignaturePlacement.nextPage")}
                        disabled={pageNumber >= pdf.numPages}
                        onClick={() => setPageNumber((value) => Math.min(pdf.numPages, value + 1))}
                    >
                        <IconChevronRight size={16} />
                    </Toolbar.Toggle>
                </Group>
            </Toolbar>
            {/* Touch has no hover to show each mode's tooltip, so the chosen one's stays in view. */}
            {touch && (
                <Text size="xs" c="dimmed" mt={6} px={2}>
                    {modeHints[cursorMode]}
                </Text>
            )}
        </>
    ) : preparingDocument ? (
        <Skeleton height={44} radius="sm" />
    ) : (
        <Text size="xs" c="dimmed">
            {t("pdfSignaturePlacement.placementControlsAreUnavailable")}
        </Text>
    );

    return (
        <Stack gap="sm">
            {toolbar}

            {error && (
                <Alert
                    color="red"
                    icon={<IconAlertCircle size={16} />}
                    title={t("pdfSignaturePlacement.pdfPreviewUnavailable")}
                >
                    {error}
                </Alert>
            )}

            <Box
                ref={containerRef}
                style={{
                    position: "relative",
                    minHeight: 360,
                    overflow: "auto",
                    background: "var(--mantine-color-gray-light)",
                    border: "1px solid var(--mantine-color-default-border)",
                    borderRadius: "var(--mantine-radius-sm)",
                    padding: narrow ? 6 : 16,
                }}
            >
                {preparingDocument && (
                    <Box
                        style={{
                            width: skeletonPageWidth,
                            maxWidth: "100%",
                            height: skeletonPageHeight,
                            margin: "0 auto",
                        }}
                    >
                        <Skeleton height="100%" radius={2} animate />
                    </Box>
                )}

                {documentReady && rendering && !error && (
                    <Box
                        style={{
                            width: pageWidth || skeletonPageWidth,
                            maxWidth: "100%",
                            height: pageHeight || skeletonPageHeight,
                            margin: "0 auto",
                        }}
                    >
                        <Skeleton height="100%" radius={2} animate />
                    </Box>
                )}

                {!rendering && pageCanvas && pageDimensions && !error && (
                    <Box
                        style={{
                            position: "relative",
                            width: pageWidth,
                            height: pageHeight,
                            margin: "0 auto",
                            background: "white",
                            boxShadow: "0 2px 12px rgba(0,0,0,0.14)",
                            // Long-press is ours; keep iOS from selecting or offering a callout.
                            WebkitTouchCallout: "none",
                            WebkitUserSelect: "none",
                            userSelect: "none",
                            cursor:
                                cursorMode !== "select" && selectedSignatory
                                    ? "crosshair"
                                    : "default",
                        }}
                    >
                        <Stage
                            width={pageWidth}
                            height={pageHeight}
                            onMouseMove={handleStagePointerMove}
                            onMouseLeave={handleStagePointerLeave}
                            onContextMenu={openContextMenu}
                            onMouseDown={(event) => {
                                if (
                                    event.evt.button !== 0 ||
                                    cursorMode === "select" ||
                                    event.target !== event.target.getStage()
                                ) {
                                    return;
                                }

                                const position = event.target.getStage()?.getPointerPosition();

                                if (position) addFieldAt(position, cursorMode === "add-all");
                            }}
                            onTouchStart={handleTouchStart}
                            onTouchMove={handleTouchMove}
                            onTouchEnd={handleTouchEnd}
                        >
                            <Layer listening={false}>
                                <KonvaImage
                                    image={pageCanvas}
                                    width={pageWidth}
                                    height={pageHeight}
                                />
                            </Layer>

                            <Layer>
                                {currentFields.map((field) => {
                                    const signatory = signatories.find(
                                        (item) => item.id === field.signatoryId,
                                    );

                                    const x = field.x * pageWidth;
                                    const y = field.y * pageHeight;
                                    const width = field.width * pageWidth;
                                    const height = field.height * pageHeight;
                                    const isSelected = selectedFieldId === field.id;

                                    return (
                                        <KonvaGroup
                                            key={field.id}
                                            id={field.id}
                                            x={x}
                                            y={y}
                                            width={width}
                                            height={height}
                                            rotation={field.rotation}
                                            opacity={field.locked ? 0.45 : 1}
                                            draggable={cursorMode === "select" && !field.locked}
                                            onClick={() => {
                                                if (cursorMode !== "select" || field.locked) return;

                                                setSelectedFieldId(field.id);
                                                onSelectedSignatoryChange(field.signatoryId);
                                            }}
                                            onTap={() => {
                                                if (cursorMode !== "select" || field.locked) return;

                                                setSelectedFieldId(field.id);
                                                onSelectedSignatoryChange(field.signatoryId);
                                            }}
                                            onDragStart={() => {
                                                if (cursorMode !== "select" || field.locked) return;

                                                setSelectedFieldId(field.id);
                                                onSelectedSignatoryChange(field.signatoryId);
                                            }}
                                            dragBoundFunc={(position) => ({
                                                x: Math.max(
                                                    0,
                                                    Math.min(pageWidth - width, position.x),
                                                ),
                                                y: Math.max(
                                                    0,
                                                    Math.min(pageHeight - height, position.y),
                                                ),
                                            })}
                                            onDragEnd={(event) => {
                                                updateField(field.id, {
                                                    x: event.target.x() / pageWidth,
                                                    y: event.target.y() / pageHeight,
                                                });
                                            }}
                                            onTransformEnd={(event) => {
                                                const node = event.target;
                                                const scaleX = node.scaleX();
                                                const scaleY = node.scaleY();

                                                const nextWidth = Math.max(
                                                    0.06,
                                                    Math.min(
                                                        0.9,
                                                        (node.width() * scaleX) / pageWidth,
                                                    ),
                                                );

                                                const nextHeight = Math.max(
                                                    0.04,
                                                    Math.min(
                                                        0.3,
                                                        (node.height() * scaleY) / pageHeight,
                                                    ),
                                                );

                                                updateField(field.id, {
                                                    x: Math.max(
                                                        0,
                                                        Math.min(
                                                            1 - nextWidth,
                                                            node.x() / pageWidth,
                                                        ),
                                                    ),
                                                    y: Math.max(
                                                        0,
                                                        Math.min(
                                                            1 - nextHeight,
                                                            node.y() / pageHeight,
                                                        ),
                                                    ),
                                                    width: nextWidth,
                                                    height: nextHeight,
                                                    rotation: node.rotation(),
                                                });

                                                node.scaleX(1);
                                                node.scaleY(1);
                                            }}
                                        >
                                            <Rect
                                                width={width}
                                                height={height}
                                                fill="rgba(34, 139, 230, 0.14)"
                                                stroke={isSelected ? "#e03131" : "#228be6"}
                                                strokeWidth={isSelected ? 2.5 : 1.5}
                                                dash={[6, 3]}
                                                cornerRadius={3}
                                            />

                                            <KonvaText
                                                text={`${signatory?.name ?? field.label ?? "Signatory"}\n${boxCaption(field)}`}
                                                lineHeight={1.2}
                                                width={width}
                                                height={height}
                                                align="center"
                                                verticalAlign="middle"
                                                fontSize={Math.max(10, Math.min(14, height * 0.28))}
                                                fill="#1864ab"
                                                ellipsis
                                            />
                                        </KonvaGroup>
                                    );
                                })}

                                {cursorMode !== "select" &&
                                    pointerPosition &&
                                    selectedSignatoryDetails &&
                                    (() => {
                                        const width = pageWidth * newBox.width;
                                        const height = pageHeight * newBox.height;
                                        const x = Math.max(
                                            0,
                                            Math.min(
                                                pageWidth - width,
                                                pointerPosition.x - width / 2,
                                            ),
                                        );
                                        const y = Math.max(
                                            0,
                                            Math.min(
                                                pageHeight - height,
                                                pointerPosition.y - height / 2,
                                            ),
                                        );
                                        const scope =
                                            cursorMode === "add-all"
                                                ? t("pdfSignaturePlacement.allPages", {
                                                      count: pdf?.numPages ?? 0,
                                                  })
                                                : t("pdfSignaturePlacement.thisPageOnly");

                                        return (
                                            <KonvaGroup listening={false} x={x} y={y}>
                                                <Rect
                                                    width={width}
                                                    height={height}
                                                    fill="rgba(64, 192, 87, 0.18)"
                                                    stroke="#2f9e44"
                                                    strokeWidth={2}
                                                    dash={[6, 4]}
                                                    cornerRadius={3}
                                                />

                                                <KonvaText
                                                    width={width}
                                                    height={height}
                                                    text={`${selectedSignatoryDetails.name} · ${boxType(newBoxType).label}\n${scope}`}
                                                    align="center"
                                                    verticalAlign="middle"
                                                    lineHeight={1.25}
                                                    fontSize={Math.max(
                                                        9,
                                                        Math.min(13, height * 0.24),
                                                    )}
                                                    fill="#2b8a3e"
                                                    ellipsis
                                                />
                                            </KonvaGroup>
                                        );
                                    })()}

                                {cursorMode === "select" && (
                                    <Transformer
                                        ref={transformerRef}
                                        rotateEnabled={false}
                                        anchorSize={touch ? 18 : 10}
                                        flipEnabled={false}
                                        keepRatio={false}
                                        enabledAnchors={[
                                            "top-left",
                                            "top-right",
                                            "bottom-left",
                                            "bottom-right",
                                            "middle-left",
                                            "middle-right",
                                            "top-center",
                                            "bottom-center",
                                        ]}
                                        boundBoxFunc={(oldBox, newBox) =>
                                            newBox.width < 55 || newBox.height < 28
                                                ? oldBox
                                                : newBox
                                        }
                                    />
                                )}
                            </Layer>
                        </Stage>

                        <Menu
                            opened={contextMenu !== null}
                            onChange={(opened) => {
                                if (!opened) setContextMenu(null);
                            }}
                            position="bottom-start"
                            offset={2}
                            shadow="md"
                            width={240}
                            withinPortal
                        >
                            <Menu.Target>
                                <Box
                                    style={{
                                        position: "absolute",
                                        left: contextMenu?.x ?? 0,
                                        top: contextMenu?.y ?? 0,
                                        width: 0,
                                        height: 0,
                                        pointerEvents: "none",
                                    }}
                                />
                            </Menu.Target>

                            <Menu.Dropdown>
                                {contextTarget && (
                                    <ActionMenuItems
                                        sections={canvasActions}
                                        item={contextTarget}
                                    />
                                )}
                            </Menu.Dropdown>
                        </Menu>
                    </Box>
                )}

                {!rendering && !error && !pageCanvas && documentReady && (
                    <Box
                        style={{
                            width: skeletonPageWidth,
                            maxWidth: "100%",
                            margin: "0 auto",
                        }}
                    >
                        <Text size="sm" c="dimmed" ta="center">
                            {t("pdfSignaturePlacement.noPdfPageTo")}
                        </Text>
                    </Box>
                )}
            </Box>
        </Stack>
    );
}
