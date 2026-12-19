import { Box, type BoxProps } from "@mantine/core";
import {
    type DragEvent as ReactDragEvent,
    type ReactNode,
    useEffect,
    useRef,
    useState,
} from "react";
import i18n from "@/i18n";

/** Whether a drag carries files, as opposed to text or a link dragged from the page. */
export function carriesFiles(event: DragEvent | ReactDragEvent): boolean {
    return event.dataTransfer?.types.includes("Files") ?? false;
}

interface FileDropZoneProps extends BoxProps {
    /** Called with the files dropped: one unless `maxFiles` allows more. */
    onFiles: (files: File[]) => void;
    /** The most files one drop may carry; a drop of more is refused whole. */
    maxFiles?: number;
    /** Called instead when the drop can't be used, such as too many files at once. */
    onRefuse: (message: string) => void;
    disabled?: boolean;
    /** Rendered inside the zone; told whether a file is being dragged over it. */
    children: (dragging: boolean) => ReactNode;
    /** The border and highlight, for pages with a palette of their own; the theme's by default. */
    colors?: { border: string; active: string; activeBackground: string };
}

/** A dashed box that takes dropped files (one by default), highlighting while a file is dragged over it. */
export default function FileDropZone({
    onFiles,
    maxFiles = 1,
    onRefuse,
    disabled = false,
    children,
    colors = {
        border: "var(--mantine-color-default-border)",
        active: "var(--mantine-primary-color-filled)",
        activeBackground: "var(--mantine-primary-color-light)",
    },
    style,
    ...boxProps
}: FileDropZoneProps) {
    const [dragging, setDragging] = useState(false);
    // dragenter and dragleave fire for every child the drag crosses, so count them.
    const depth = useRef(0);

    // A file dropped just outside the zone would otherwise be opened by the browser, leaving the app.
    useEffect(() => {
        const keepFileInPage = (event: DragEvent) => {
            if (carriesFiles(event)) event.preventDefault();
        };
        window.addEventListener("dragover", keepFileInPage);
        window.addEventListener("drop", keepFileInPage);

        return () => {
            window.removeEventListener("dragover", keepFileInPage);
            window.removeEventListener("drop", keepFileInPage);
        };
    }, []);

    function drop(event: ReactDragEvent) {
        event.preventDefault();
        // So a page-wide drop target underneath doesn't take the same files.
        event.stopPropagation();
        depth.current = 0;
        setDragging(false);

        if (disabled) return;

        const files = Array.from(event.dataTransfer.files);
        if (files.length === 0) return;
        if (files.length > maxFiles) {
            onRefuse(i18n.t("drop.tooMany", { count: maxFiles }));
            return;
        }

        onFiles(files);
    }

    return (
        <Box
            {...boxProps}
            onDragEnter={(event) => {
                if (!carriesFiles(event) || disabled) return;
                depth.current += 1;
                setDragging(true);
            }}
            onDragLeave={(event) => {
                if (!carriesFiles(event)) return;
                depth.current = Math.max(0, depth.current - 1);
                if (depth.current === 0) setDragging(false);
            }}
            onDragOver={(event) => {
                if (!carriesFiles(event)) return;
                event.preventDefault();
                event.dataTransfer.dropEffect = disabled ? "none" : "copy";
            }}
            onDrop={drop}
            style={{
                borderRadius: "var(--mantine-radius-md)",
                // The caller's style next, so the drag highlight shows over a background it sets.
                ...(typeof style === "object" ? style : {}),
                border: `2px dashed ${dragging ? colors.active : colors.border}`,
                ...(dragging && { backgroundColor: colors.activeBackground }),
                transition: "background-color 120ms, border-color 120ms",
            }}
        >
            {children(dragging)}
        </Box>
    );
}
