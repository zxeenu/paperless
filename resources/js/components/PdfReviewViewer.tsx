import { ActionIcon, Alert, Box, Group, Paper, Skeleton, Text } from "@mantine/core";
import { IconAlertCircle, IconChevronLeft, IconChevronRight } from "@tabler/icons-react";
import type { PDFDocumentProxy } from "pdfjs-dist";
import * as pdfjs from "pdfjs-dist";
import pdfWorkerUrl from "pdfjs-dist/build/pdf.worker.min?url";
import type { RenderTask } from "pdfjs-dist/types/src/display/api";
import { type ReactNode, useEffect, useRef, useState } from "react";

import { useTranslation } from "react-i18next";

pdfjs.GlobalWorkerOptions.workerSrc = pdfWorkerUrl;

export interface ReviewBox {
    id: string;
    page: number;
    /** Position and size as fractions of the page. */
    x: number;
    y: number;
    width: number;
    height: number;
}

interface PdfReviewViewerProps<Placed extends ReviewBox> {
    url: string;
    boxes: Placed[];
    /** What each box will be filled with, previewed inside it. */
    renderBox: (box: Placed) => ReactNode;
    page: number;
    onPageChange: (page: number) => void;
}

/** A read-only PDF, one page at a time, with the signatory's boxes drawn over it. */
export default function PdfReviewViewer<Placed extends ReviewBox>({
    url,
    boxes,
    renderBox,
    page,
    onPageChange,
}: PdfReviewViewerProps<Placed>) {
    const { t } = useTranslation("workflows");

    const containerRef = useRef<HTMLDivElement>(null);
    const canvasRef = useRef<HTMLCanvasElement>(null);
    const [width, setWidth] = useState(0);
    const [pdf, setPdf] = useState<PDFDocumentProxy | null>(null);
    const [aspect, setAspect] = useState<number | null>(null);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        const element = containerRef.current;
        if (!element) return;

        const observer = new ResizeObserver((entries) => {
            const next = entries[0]?.contentRect.width;
            if (next) setWidth(Math.floor(next));
        });

        observer.observe(element);

        return () => observer.disconnect();
    }, []);

    useEffect(() => {
        let cancelled = false;
        const loadingTask = pdfjs.getDocument({ url });

        setPdf(null);
        setError(null);

        loadingTask.promise
            .then((loaded) => {
                if (!cancelled) setPdf(loaded);
            })
            .catch((loadError: unknown) => {
                if (!cancelled) {
                    setError(
                        loadError instanceof Error
                            ? loadError.message
                            : t("pdfReviewViewer.thePdfCouldNot"),
                    );
                }
            });

        return () => {
            cancelled = true;
            void loadingTask.destroy();
        };
    }, [url, t]);

    useEffect(() => {
        const canvas = canvasRef.current;
        if (!pdf || !canvas || width === 0) return;

        let cancelled = false;
        let renderTask: RenderTask | null = null;

        pdf.getPage(page)
            .then((pdfPage) => {
                if (cancelled) return;

                const base = pdfPage.getViewport({ scale: 1 });
                const outputScale = Math.max(1.5, window.devicePixelRatio || 1);
                const viewport = pdfPage.getViewport({ scale: (width / base.width) * outputScale });
                const context = canvas.getContext("2d");
                if (!context) return;

                canvas.width = Math.ceil(viewport.width);
                canvas.height = Math.ceil(viewport.height);
                setAspect(base.height / base.width);

                renderTask = pdfPage.render({ canvas, canvasContext: context, viewport });

                return renderTask.promise;
            })
            .catch((renderError: unknown) => {
                if (cancelled) return;
                if (
                    renderError instanceof Error &&
                    renderError.name === "RenderingCancelledException"
                )
                    return;

                setError(t("pdfReviewViewer.thisPageCouldNot"));
            });

        return () => {
            cancelled = true;
            renderTask?.cancel();
        };
    }, [pdf, page, width, t]);

    const pageCount = pdf?.numPages ?? 0;
    const pageBoxes = boxes.filter((box) => box.page === page);

    return (
        <Paper withBorder radius="sm" p="sm">
            <Group justify="space-between" mb="sm">
                <Text size="sm" c="dimmed">
                    {pageCount
                        ? t("pdfReviewViewer.pageOf", { page, pageCount })
                        : t("pdfReviewViewer.openingDocument")}
                </Text>
                <Group gap={4}>
                    <ActionIcon
                        variant="default"
                        aria-label={t("pdfReviewViewer.previousPage")}
                        disabled={page <= 1}
                        onClick={() => onPageChange(page - 1)}
                    >
                        <IconChevronLeft size={16} />
                    </ActionIcon>
                    <ActionIcon
                        variant="default"
                        aria-label={t("pdfReviewViewer.nextPage")}
                        disabled={!pageCount || page >= pageCount}
                        onClick={() => onPageChange(page + 1)}
                    >
                        <IconChevronRight size={16} />
                    </ActionIcon>
                </Group>
            </Group>

            {error && (
                <Alert color="red" variant="light" icon={<IconAlertCircle size={16} />} mb="sm">
                    {error}
                </Alert>
            )}

            <Box ref={containerRef} pos="relative" style={{ width: "100%" }}>
                {!pdf && !error && <Skeleton h={480} />}

                {/* Letters are drawn one by one: a page set right to left would misplace their vowel signs. */}
                <canvas
                    dir="ltr"
                    ref={canvasRef}
                    style={{
                        display: pdf ? "block" : "none",
                        width: "100%",
                        height: aspect ? width * aspect : undefined,
                        boxShadow: "var(--mantine-shadow-xs)",
                    }}
                />

                {pdf &&
                    pageBoxes.map((box) => (
                        <Box
                            key={box.id}
                            pos="absolute"
                            left={`${box.x * 100}%`}
                            top={`${box.y * 100}%`}
                            w={`${box.width * 100}%`}
                            h={`${box.height * 100}%`}
                            style={{
                                border: "2px dashed var(--mantine-color-blue-5)",
                                background: "rgba(34, 139, 230, 0.08)",
                                borderRadius: 4,
                                display: "flex",
                                alignItems: "center",
                                justifyContent: "center",
                                overflow: "hidden",
                            }}
                        >
                            {renderBox(box)}
                        </Box>
                    ))}
            </Box>
        </Paper>
    );
}
