import { Box, Button, Group, Modal, Stack, Text } from "@mantine/core";
import { IconArrowBackUp, IconEraser } from "@tabler/icons-react";
import { type PointerEvent, useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import i18n from "@/i18n";
import { MAX_IMAGE_PIXELS, MAX_IMAGE_SIDE } from "@/lib/images";

type Point = { x: number; y: number };
type Stroke = Point[];

const INK = "#1b2a6b";
const LINE_WIDTH = 2.6;
const PAD_HEIGHT = 220;
/** Saved signatures are drawn this many times larger than on screen, to stay sharp when stamped. */
const EXPORT_SCALE = 3;
const EXPORT_MARGIN = 12;

/** Draws `strokes` as smooth lines, passing through the midpoints between recorded points. */
function drawStrokes(context: CanvasRenderingContext2D, strokes: Stroke[]) {
    context.strokeStyle = INK;
    context.fillStyle = INK;
    context.lineWidth = LINE_WIDTH;
    context.lineCap = "round";
    context.lineJoin = "round";

    for (const stroke of strokes) {
        const [first, ...rest] = stroke;
        if (!first) continue;

        if (rest.length === 0) {
            context.beginPath();
            context.arc(first.x, first.y, LINE_WIDTH / 2, 0, Math.PI * 2);
            context.fill();
            continue;
        }

        context.beginPath();
        context.moveTo(first.x, first.y);
        for (let index = 1; index < stroke.length - 1; index++) {
            const point = stroke[index];
            const next = stroke[index + 1];
            context.quadraticCurveTo(
                point.x,
                point.y,
                (point.x + next.x) / 2,
                (point.y + next.y) / 2,
            );
        }
        const last = stroke[stroke.length - 1];
        context.lineTo(last.x, last.y);
        context.stroke();
    }
}

/** The strokes, cropped to their bounds and enlarged, as a PNG with a transparent background. */
function exportSignature(strokes: Stroke[]): Promise<File> {
    const points = strokes.flat();
    const left = Math.min(...points.map((point) => point.x)) - EXPORT_MARGIN;
    const top = Math.min(...points.map((point) => point.y)) - EXPORT_MARGIN;
    const right = Math.max(...points.map((point) => point.x)) + EXPORT_MARGIN;
    const bottom = Math.max(...points.map((point) => point.y)) + EXPORT_MARGIN;

    // Sharp, but within what the server accepts, however large the pad was drawn on.
    const [width, height] = [right - left, bottom - top];
    const scale = Math.min(
        EXPORT_SCALE,
        (MAX_IMAGE_SIDE - 1) / width,
        (MAX_IMAGE_SIDE - 1) / height,
        Math.sqrt(MAX_IMAGE_PIXELS / (width * height)) * 0.99,
    );

    const canvas = document.createElement("canvas");
    canvas.width = Math.ceil(width * scale);
    canvas.height = Math.ceil(height * scale);

    const context = canvas.getContext("2d");
    if (!context)
        return Promise.reject(new Error(i18n.t("signatures:signaturePad.yourBrowserCanT")));
    context.scale(scale, scale);
    context.translate(-left, -top);
    drawStrokes(context, strokes);

    return new Promise((resolve, reject) =>
        canvas.toBlob((blob) => {
            if (blob) resolve(new File([blob], "signature.png", { type: "image/png" }));
            else reject(new Error(i18n.t("signatures:signaturePad.yourSignatureCouldnT")));
        }, "image/png"),
    );
}

/** A dialog to draw a signature with a mouse, finger or pen, handed back as a PNG file. */
export default function SignaturePad({
    opened,
    onClose,
    onSave,
}: {
    opened: boolean;
    onClose: () => void;
    onSave: (file: File) => void;
}) {
    const { t } = useTranslation("signatures");

    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const drawing = useRef<Stroke | null>(null);
    const [strokes, setStrokes] = useState<Stroke[]>([]);
    const [saving, setSaving] = useState(false);

    const redraw = useCallback((current: Stroke[]) => {
        const canvas = canvasRef.current;
        const context = canvas?.getContext("2d");
        if (!canvas || !context) return;

        const ratio = window.devicePixelRatio || 1;
        // The layout size, unlike the on-screen size, ignores the dialog's opening animation...
        const { clientWidth: width, clientHeight: height } = canvas;
        if (canvas.width !== Math.round(width * ratio)) {
            canvas.width = Math.round(width * ratio);
            canvas.height = Math.round(height * ratio);
        }

        context.setTransform(ratio, 0, 0, ratio, 0, 0);
        context.clearRect(0, 0, width, height);
        drawStrokes(context, current);
    }, []);

    const attach = useCallback(
        (canvas: HTMLCanvasElement | null) => {
            canvasRef.current = canvas;
            if (canvas) redraw([]);
        },
        [redraw],
    );

    useEffect(() => {
        redraw(strokes);
    }, [strokes, redraw]);

    useEffect(() => {
        const resize = () => redraw(strokes);
        window.addEventListener("resize", resize);
        return () => window.removeEventListener("resize", resize);
    }, [strokes, redraw]);

    function pointFrom(event: PointerEvent<HTMLCanvasElement>): Point {
        const bounds = event.currentTarget.getBoundingClientRect();
        return { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
    }

    function start(event: PointerEvent<HTMLCanvasElement>) {
        event.currentTarget.setPointerCapture(event.pointerId);
        drawing.current = [pointFrom(event)];
        redraw([...strokes, drawing.current]);
    }

    function move(event: PointerEvent<HTMLCanvasElement>) {
        if (!drawing.current) return;

        drawing.current.push(pointFrom(event));
        redraw([...strokes, drawing.current]);
    }

    function end() {
        const stroke = drawing.current;
        drawing.current = null;
        if (stroke) setStrokes((current) => [...current, stroke]);
    }

    function close() {
        setStrokes([]);
        onClose();
    }

    async function save() {
        setSaving(true);
        try {
            onSave(await exportSignature(strokes));
            close();
        } finally {
            setSaving(false);
        }
    }

    return (
        <Modal
            opened={opened}
            onClose={close}
            title={t("signaturePad.drawYourSignature")}
            size="lg"
            centered
        >
            <Stack gap="sm">
                <Box
                    pos="relative"
                    style={{
                        border: "1px solid var(--mantine-color-default-border)",
                        borderRadius: "var(--mantine-radius-sm)",
                        // White in both themes, as the signature will look on paper.
                        background: "white",
                    }}
                >
                    <canvas
                        ref={attach}
                        aria-label={t("signaturePad.signatureDrawingArea")}
                        onPointerDown={start}
                        onPointerMove={move}
                        onPointerUp={end}
                        onPointerCancel={end}
                        style={{
                            display: "block",
                            width: "100%",
                            height: PAD_HEIGHT,
                            touchAction: "none",
                            cursor: "crosshair",
                        }}
                    />
                    <Box
                        pos="absolute"
                        left={24}
                        right={24}
                        bottom={48}
                        style={{ borderBottom: "1px dashed #ced4da", pointerEvents: "none" }}
                    />
                    {strokes.length === 0 && (
                        <Text
                            pos="absolute"
                            top="40%"
                            left={0}
                            right={0}
                            ta="center"
                            size="sm"
                            c="gray.5"
                            style={{ pointerEvents: "none" }}
                        >
                            {t("signaturePad.signHereWithYour")}
                        </Text>
                    )}
                </Box>

                <Group justify="space-between">
                    <Group gap="xs">
                        <Button
                            variant="default"
                            size="xs"
                            leftSection={<IconArrowBackUp size={14} />}
                            disabled={strokes.length === 0}
                            onClick={() => setStrokes((current) => current.slice(0, -1))}
                        >
                            {t("signaturePad.undo")}
                        </Button>
                        <Button
                            variant="default"
                            size="xs"
                            leftSection={<IconEraser size={14} />}
                            disabled={strokes.length === 0}
                            onClick={() => setStrokes([])}
                        >
                            {t("signaturePad.clear")}
                        </Button>
                    </Group>
                    <Group gap="xs">
                        <Button variant="subtle" size="xs" color="gray" onClick={close}>
                            {t("signaturePad.cancel")}
                        </Button>
                        <Button
                            size="xs"
                            disabled={strokes.length === 0}
                            loading={saving}
                            onClick={save}
                        >
                            {t("signaturePad.saveSignature")}
                        </Button>
                    </Group>
                </Group>
            </Stack>
        </Modal>
    );
}
