import {
    ActionIcon,
    Alert,
    Badge,
    Box,
    Group,
    Menu,
    Paper,
    SegmentedControl,
    Skeleton,
    Stack,
    Text,
    Tooltip,
} from "@mantine/core";
import {
    IconAlertCircle,
    IconCheck,
    IconChevronLeft,
    IconChevronRight,
    IconFileText,
    IconLayersOff,
    IconMinus,
    IconPlus,
    IconPointer,
    IconResize,
    IconSquarePlus,
    IconTrash,
} from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import type Konva from "konva";
import type { PDFDocumentProxy } from "pdfjs-dist";
import * as pdfjs from "pdfjs-dist";
import pdfWorkerUrl from "pdfjs-dist/build/pdf.worker.min?url";
import type { RenderTask } from "pdfjs-dist/types/src/display/api";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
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
import { api } from "@/lib/api";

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
}

interface PdfSignaturePlacementProps {
    documentId: string | number;
    filename: string;
    signatories: PlacementSignatory[];
    fields: SignatureField[];
    onFieldsChange: (fields: SignatureField[]) => void;
    selectedSignatory: string | null;
    onSelectedSignatoryChange: (id: string | null) => void;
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
    { value: "small", label: "Small" },
    { value: "medium", label: "Medium" },
    { value: "large", label: "Large" },
];

const CURSOR_MODES: { value: CursorMode; label: string; icon: typeof IconPointer }[] = [
    { value: "select", label: "Select", icon: IconPointer },
    { value: "add", label: "Place on page", icon: IconSquarePlus },
    { value: "add-all", label: "Place on all pages", icon: IconLayersOff },
];

type ContextMenuState = {
    x: number;
    y: number;
    fieldId: string | null;
};

/** What was right-clicked: a box, or an empty point on the page. */
type CanvasTarget = {
    x: number;
    y: number;
    field: SignatureField | null;
};

export default function PdfSignaturePlacement({
    documentId,
    filename,
    signatories,
    fields,
    onFieldsChange,
    selectedSignatory,
    onSelectedSignatoryChange,
}: PdfSignaturePlacementProps) {
    const [pdf, setPdf] = useState<PDFDocumentProxy | null>(null);
    const [pageNumber, setPageNumber] = useState(1);
    const [pageDimensions, setPageDimensions] = useState<PageDimensions | null>(null);
    const [pageCanvas, setPageCanvas] = useState<HTMLCanvasElement | null>(null);
    const [rendering, setRendering] = useState(false);
    const [renderError, setRenderError] = useState<string | null>(null);
    const [zoom, setZoom] = useState(1);
    const [selectedFieldId, setSelectedFieldId] = useState<string | null>(null);
    const [cursorMode, setCursorMode] = useState<CursorMode>("select");
    const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
    const [newBoxSize, setNewBoxSize] = useState<BoxSizeName>("medium");
    const newBox = BOX_SIZES[newBoxSize];
    const [pointerPosition, setPointerPosition] = useState<{ x: number; y: number } | null>(null);
    const [containerWidth, setContainerWidth] = useState(640);

    const containerRef = useRef<HTMLDivElement>(null);
    const transformerRef = useRef<Konva.Transformer>(null);

    const downloadLinkQuery = useQuery({
        queryKey: ["document-download-link", documentId],
        queryFn: async ({ signal }) => {
            const { data, error } = await api.GET("/documents/{document}/download-link", {
                params: {
                    path: {
                        document: String(documentId),
                    },
                },
                signal,
            });

            if (error || typeof data?.url !== "string" || data.url.length === 0) {
                throw new Error("Unable to retrieve the document download link.");
            }

            return data.url;
        },
        staleTime: 4 * 60 * 1000,
        retry: 1,
    });

    const pdfQuery = useQuery({
        queryKey: ["document-pdf", documentId],
        queryFn: async ({ signal }) => {
            const url = downloadLinkQuery.data;

            if (!url) {
                throw new Error("The document download link is unavailable.");
            }

            const response = await fetch(url, { signal });

            if (!response.ok) {
                throw new Error("Unable to download the PDF.");
            }

            return response.arrayBuffer();
        },
        enabled: downloadLinkQuery.isSuccess,
        staleTime: Infinity,
        retry: 1,
    });

    const preparationError = downloadLinkQuery.error ?? pdfQuery.error;

    const error =
        renderError ??
        (preparationError instanceof Error
            ? preparationError.message
            : preparationError
              ? "The document could not be prepared."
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
                    loadError instanceof Error ? loadError.message : "The PDF could not be opened.",
                );
            });

        return () => {
            cancelled = true;
            void loadingTask.destroy();
        };
    }, [pdfQuery.data]);

    useEffect(() => {
        let cancelled = false;
        let renderTask: RenderTask | null = null;

        async function renderPage() {
            if (!pdf) return;

            setRendering(true);
            setRenderError(null);
            setPageCanvas(null);

            try {
                const page = await pdf.getPage(pageNumber);
                if (cancelled) return;

                const baseViewport = page.getViewport({ scale: 1 });
                const availableWidth = Math.max(260, containerWidth - 32);
                const fitScale = Math.min(availableWidth / baseViewport.width, 1.25);
                const displayScale = fitScale * zoom;
                const outputScale = Math.max(1.5, window.devicePixelRatio || 1);
                const viewport = page.getViewport({ scale: displayScale * outputScale });

                const canvas = window.document.createElement("canvas");
                canvas.width = Math.ceil(viewport.width);
                canvas.height = Math.ceil(viewport.height);

                const context = canvas.getContext("2d");
                if (!context) {
                    throw new Error("Unable to create the PDF preview canvas.");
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
                            : "Unable to render this PDF page.",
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
    }, [pdf, pageNumber, zoom, containerWidth]);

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

    const pageWidth = pageDimensions ? Math.min(containerWidth - 32, 760) * zoom : 0;

    const pageHeight =
        pageDimensions && pageWidth
            ? pageWidth * (pageDimensions.height / pageDimensions.width)
            : 0;

    const skeletonPageWidth = Math.min(containerWidth - 32, 760);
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
            }));

            onFieldsChange([...fields, ...newFields]);

            setSelectedFieldId(newFields.find((field) => field.page === pageNumber)?.id ?? null);
        },
        [
            fields,
            newBox,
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

    function openContextMenu(event: Konva.KonvaEventObject<PointerEvent>) {
        event.evt.preventDefault();

        const position = event.target.getStage()?.getPointerPosition();
        if (!position) return;

        // A box's rectangle and label sit inside its group, which carries the field's id.
        const fieldId =
            [event.target.id(), event.target.getParent()?.id()].find(
                (id) => id && fields.some((field) => field.id === id),
            ) ?? null;

        if (fieldId) {
            const field = fields.find((item) => item.id === fieldId);

            setCursorMode("select");
            setSelectedFieldId(fieldId);
            if (field) onSelectedSignatoryChange(field.signatoryId);
        }

        setContextMenu({ x: position.x, y: position.y, fieldId });
    }

    const contextTarget: CanvasTarget | null = contextMenu && {
        x: contextMenu.x,
        y: contextMenu.y,
        field: fields.find((field) => field.id === contextMenu.fieldId) ?? null,
    };

    const signatoryName = (id: string) =>
        signatories.find((signatory) => signatory.id === id)?.name ?? "Signatory";

    const canvasActions: ActionSection<CanvasTarget>[] = [
        {
            label: (target) => (target.field ? signatoryName(target.field.signatoryId) : ""),
            hidden: (target) => target.field === null,
            actions: [
                ...BOX_SIZE_OPTIONS.map(({ value, label }) => ({
                    key: `resize-${value}`,
                    label: `Resize to ${label.toLowerCase()}`,
                    icon: <IconResize size={15} />,
                    checked: (target: CanvasTarget) =>
                        target.field?.width === BOX_SIZES[value].width &&
                        target.field?.height === BOX_SIZES[value].height,
                    run: (target: CanvasTarget) => {
                        if (target.field) resizeField(target.field.id, BOX_SIZES[value]);
                    },
                })),
                {
                    key: "delete-box",
                    label: "Delete box",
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
                    ? `Place for ${selectedSignatoryDetails.name}`
                    : "Place a signature box",
            hidden: (target) => target.field !== null,
            actions: [
                {
                    key: "add-here",
                    label: "Add box here",
                    icon: <IconSquarePlus size={15} />,
                    disabled: () =>
                        !selectedSignatoryDetails && "Choose a signatory in the sidebar first.",
                    run: (target) => addFieldAt(target, false),
                },
                {
                    key: "add-here-every-page",
                    label: "Add box here on every page",
                    icon: <IconLayersOff size={15} />,
                    disabled: () =>
                        !selectedSignatoryDetails && "Choose a signatory in the sidebar first.",
                    run: (target) => addFieldAt(target, true),
                },
            ],
        },
        {
            label: "New box size",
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
            label: "Cursor mode",
            actions: CURSOR_MODES.map(({ value, label, icon: Icon }) => ({
                key: `mode-${value}`,
                label,
                icon: <Icon size={15} />,
                checked: () => cursorMode === value,
                run: () => setCursorMode(value),
            })),
        },
    ];

    return (
        <Stack gap="sm">
            <Paper withBorder radius="sm" p="sm">
                <Group justify="space-between" align="center" wrap="nowrap">
                    <Group gap="xs" wrap="nowrap" style={{ minWidth: 0 }}>
                        <IconFileText size={17} />
                        <Text size="sm" fw={500} lineClamp={1}>
                            {filename}
                        </Text>
                    </Group>

                    {documentReady ? (
                        <Badge variant="light">
                            {pdf.numPages} {pdf.numPages === 1 ? "page" : "pages"}
                        </Badge>
                    ) : (
                        <Skeleton width={64} height={22} radius="xl" visible={preparingDocument} />
                    )}
                </Group>
            </Paper>

            <Paper withBorder radius="sm" p="sm">
                {documentReady ? (
                    <Group justify="space-between" align="center">
                        <Group gap="xs">
                            <Tooltip label="Zoom out">
                                <ActionIcon
                                    variant="default"
                                    aria-label="Zoom out"
                                    disabled={zoom <= 0.6}
                                    onClick={() => setZoom((value) => Math.max(0.6, value - 0.1))}
                                >
                                    <IconMinus size={15} />
                                </ActionIcon>
                            </Tooltip>

                            <Text size="xs" c="dimmed" w={42} ta="center">
                                {Math.round(zoom * 100)}%
                            </Text>

                            <Tooltip label="Zoom in">
                                <ActionIcon
                                    variant="default"
                                    aria-label="Zoom in"
                                    disabled={zoom >= 1.8}
                                    onClick={() => setZoom((value) => Math.min(1.8, value + 0.1))}
                                >
                                    <IconPlus size={15} />
                                </ActionIcon>
                            </Tooltip>
                        </Group>

                        <Group gap={6}>
                            <ActionIcon
                                variant="default"
                                aria-label="Previous page"
                                disabled={pageNumber <= 1}
                                onClick={() => setPageNumber((value) => Math.max(1, value - 1))}
                            >
                                <IconChevronLeft size={16} />
                            </ActionIcon>

                            <Text size="xs" c="dimmed">
                                Page {pageNumber} of {pdf.numPages}
                            </Text>

                            <ActionIcon
                                variant="default"
                                aria-label="Next page"
                                disabled={pageNumber >= pdf.numPages}
                                onClick={() =>
                                    setPageNumber((value) => Math.min(pdf.numPages, value + 1))
                                }
                            >
                                <IconChevronRight size={16} />
                            </ActionIcon>
                        </Group>
                    </Group>
                ) : (
                    <Group justify="space-between" align="center">
                        <Group gap="xs">
                            <Skeleton circle height={30} />
                            <Skeleton width={42} height={12} />
                            <Skeleton circle height={30} />
                        </Group>

                        <Group gap={6}>
                            <Skeleton circle height={30} />
                            <Skeleton width={88} height={12} />
                            <Skeleton circle height={30} />
                        </Group>
                    </Group>
                )}
            </Paper>

            {error && (
                <Alert
                    color="red"
                    icon={<IconAlertCircle size={16} />}
                    title="PDF preview unavailable"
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
                    padding: 16,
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
                            onTouchStart={(event) => {
                                if (
                                    cursorMode === "select" ||
                                    event.target !== event.target.getStage()
                                ) {
                                    return;
                                }

                                const position = event.target.getStage()?.getPointerPosition();

                                if (position) addFieldAt(position, cursorMode === "add-all");
                            }}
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
                                            draggable={cursorMode === "select"}
                                            onClick={() => {
                                                if (cursorMode !== "select") return;

                                                setSelectedFieldId(field.id);
                                                onSelectedSignatoryChange(field.signatoryId);
                                            }}
                                            onTap={() => {
                                                if (cursorMode !== "select") return;

                                                setSelectedFieldId(field.id);
                                                onSelectedSignatoryChange(field.signatoryId);
                                            }}
                                            onDragStart={() => {
                                                if (cursorMode !== "select") return;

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
                                                text={signatory?.name ?? "Signatory"}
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
                                                ? `All ${pdf?.numPages ?? ""} pages`
                                                : "This page only";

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
                                                    text={`${selectedSignatoryDetails.name}\n${scope}`}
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
                            No PDF page to display.
                        </Text>
                    </Box>
                )}
            </Box>

            <Paper withBorder radius="sm" p="sm">
                {documentReady ? (
                    <Stack gap="sm">
                        <Group justify="space-between" align="center" wrap="wrap">
                            <Box>
                                <Text size="sm" fw={600}>
                                    Cursor mode
                                </Text>

                                <Text size="xs" c="dimmed">
                                    {cursorMode === "select"
                                        ? "Select boxes to move, resize or delete them."
                                        : selectedSignatoryDetails
                                          ? cursorMode === "add-all"
                                              ? `Click once to place a signature box for ${selectedSignatoryDetails.name} at the same position on every page.`
                                              : `Click the PDF to place a signature box for ${selectedSignatoryDetails.name} on this page.`
                                          : "Choose a signatory in the sidebar before adding a box."}
                                </Text>
                            </Box>

                            <Group gap="xs">
                                <SegmentedControl
                                    value={cursorMode}
                                    onChange={(value) => setCursorMode(value as CursorMode)}
                                    data={CURSOR_MODES.map(({ value, label, icon: Icon }) => ({
                                        value,
                                        label: (
                                            <Group gap={6} wrap="nowrap">
                                                <Icon size={15} />
                                                {label}
                                            </Group>
                                        ),
                                    }))}
                                />

                                <Tooltip label="Delete selected box">
                                    <ActionIcon
                                        color="red"
                                        variant="light"
                                        size="lg"
                                        aria-label="Delete selected signature box"
                                        disabled={cursorMode !== "select" || !selectedField}
                                        onClick={deleteSelectedField}
                                    >
                                        <IconTrash size={17} />
                                    </ActionIcon>
                                </Tooltip>
                            </Group>
                        </Group>

                        <Group justify="space-between">
                            <Text size="xs" c="dimmed">
                                {cursorMode === "select"
                                    ? "Select mode: click a box, drag to move, use handles to resize, or press Delete. Right-click for more."
                                    : cursorMode === "add-all"
                                      ? "Place on all pages: one click places a box at the same position on every page. Right-click to change the box size."
                                      : "Place on page: the preview follows your cursor; click an empty area of the PDF to place it. Right-click to change the box size."}
                            </Text>

                            <Text size="xs" c="dimmed">
                                {fields.length} field{fields.length === 1 ? "" : "s"} ·{" "}
                                {currentFields.length} on this page
                            </Text>
                        </Group>

                        {selectedField && cursorMode === "select" && (
                            <Text size="xs" c="dimmed">
                                Selected:{" "}
                                {signatories.find((item) => item.id === selectedField.signatoryId)
                                    ?.name ?? "Signatory"}
                            </Text>
                        )}
                    </Stack>
                ) : preparingDocument ? (
                    <Stack gap="sm">
                        <Group justify="space-between" align="center">
                            <Box style={{ flex: 1 }}>
                                <Skeleton height={14} width={110} mb={8} />
                                <Skeleton height={12} width="75%" />
                            </Box>

                            <Group gap="xs">
                                <Skeleton height={34} width={220} radius="sm" />
                                <Skeleton height={34} width={34} radius="sm" />
                            </Group>
                        </Group>

                        <Group justify="space-between">
                            <Skeleton height={12} width="65%" />
                            <Skeleton height={12} width={90} />
                        </Group>
                    </Stack>
                ) : (
                    <Text size="xs" c="dimmed">
                        Placement controls are unavailable because the PDF could not be prepared.
                    </Text>
                )}
            </Paper>
        </Stack>
    );
}
