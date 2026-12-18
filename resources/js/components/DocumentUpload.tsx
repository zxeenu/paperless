import {
    ActionIcon,
    Alert,
    Button,
    Checkbox,
    FileButton,
    Group,
    Overlay,
    Paper,
    Progress,
    Stack,
    Text,
} from "@mantine/core";
import { IconAlertCircle, IconCheck, IconCloudUpload, IconFile, IconX } from "@tabler/icons-react";
import { useEffect, useRef, useState } from "react";
import FileDropZone, { carriesFiles } from "@/components/FileDropZone";
import { api } from "@/lib/api";

interface DocumentUploadProps {
    /** The largest PDF the platform accepts. */
    maxBytes: number;
    /** Files to start with, such as ones dropped on the page. */
    initialFiles?: File[];
    /** The folders the uploader may add documents to, offered to add every upload to. */
    folders?: { id: string; name: string }[];
    /** Called as each file finishes uploading. */
    onUploaded?: (key: string) => void;
    /** Called a moment after every file uploaded, so the ticks are seen before the drawer closes. */
    onFinished?: () => void;
}

/** Why the file can't be uploaded, if it can't. The server checks again, and checks the PDF itself once it arrives. */
export function fileRefusal(file: File, maxBytes: number): string | null {
    if (file.type !== "application/pdf" || !file.name.toLowerCase().endsWith(".pdf")) {
        return "Only PDF files can be uploaded.";
    }
    if (file.size === 0) return "The file is empty.";
    if (file.size > maxBytes) return `PDFs can be at most ${formatBytes(maxBytes)}.`;

    return null;
}

function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;

    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

interface UploadFileOptions {
    url: string;
    method: string;
    headers: Record<string, string>;
    file: File;
    onProgress: (progress: number) => void;
}

function uploadFile({ url, method, headers, file, onProgress }: UploadFileOptions): Promise<void> {
    return new Promise((resolve, reject) => {
        const xhr = new XMLHttpRequest();

        xhr.open(method, url);

        Object.entries(headers).forEach(([key, value]) => {
            xhr.setRequestHeader(key, value);
        });

        xhr.upload.onprogress = (event) => {
            if (event.lengthComputable) {
                onProgress(Math.round((event.loaded / event.total) * 100));
            }
        };

        xhr.onload = () => {
            if (xhr.status >= 200 && xhr.status < 300) {
                resolve();
            } else {
                reject(new Error(`Storage upload failed (${xhr.status}).`));
            }
        };

        xhr.onerror = () => reject(new Error("Network error during upload."));
        xhr.onabort = () => reject(new Error("Upload was cancelled."));

        xhr.send(file);
    });
}

/** Starts an upload with the server, sends the file to storage and returns its storage key. */
export async function uploadDocument(
    file: File,
    folderIds: string[],
    onProgress: (progress: number) => void,
): Promise<string> {
    const { data: upload, error } = await api.POST("/documents/upload/start", {
        headers: {
            Accept: "application/json",
            "X-Requested-With": "XMLHttpRequest",
        },
        body: {
            original_filename: file.name,
            content_type: file.type || "application/octet-stream",
            size_bytes: file.size,
            folder_ids: folderIds,
        },
    });

    if (error) {
        throw new Error("message" in error ? String(error.message) : "Could not start the upload.");
    }

    if (!upload) {
        throw new Error("Could not generate an upload link.");
    }

    await uploadFile({
        url: upload.url,
        method: upload.method,
        headers: upload.headers,
        file,
        onProgress,
    });

    return upload.key;
}

/** The most PDFs uploaded together, so a stray folder's worth doesn't flood storage. */
export const MAX_FILES_PER_DROP = 5;

/** How long the finished list stays in view before `onFinished`. */
const FINISHED_PAUSE_MS = 1500;

interface PendingUpload {
    id: string;
    file: File;
    /** Why it won't be uploaded, if it won't. */
    refusal: string | null;
    status: "pending" | "uploading" | "uploaded" | "failed";
    progress: number;
    error?: string;
}

function queued(file: File, maxBytes: number): PendingUpload {
    return {
        id: crypto.randomUUID(),
        file,
        refusal: fileRefusal(file, maxBytes),
        status: "pending",
        progress: 0,
    };
}

function tooManyFiles(count: number): string {
    return `Up to ${MAX_FILES_PER_DROP} PDFs can be uploaded at a time, and that would be ${count}. Remove some to add others.`;
}

function isSameFile(a: File, b: File): boolean {
    return a.name === b.name && a.size === b.size && a.lastModified === b.lastModified;
}

/**
 * The upload drawer's box: PDFs dropped on it or chosen collect in a list, where any can be
 * removed, and upload together once the button under the list is pressed.
 */
export default function DocumentUpload({
    maxBytes,
    initialFiles = [],
    folders = [],
    onUploaded,
    onFinished,
}: DocumentUploadProps) {
    const tooMany = initialFiles.length > MAX_FILES_PER_DROP;
    // Files dropped on the page arrive with the drawer, listed from the start.
    const [pending, setPending] = useState<PendingUpload[]>(() =>
        tooMany ? [] : initialFiles.map((file) => queued(file, maxBytes)),
    );
    const [refusal, setRefusal] = useState<string | null>(() =>
        tooMany ? tooManyFiles(initialFiles.length) : null,
    );
    const [phase, setPhase] = useState<"choosing" | "uploading" | "finished">("choosing");
    const [folderIds, setFolderIds] = useState<string[]>([]);
    const started = phase !== "choosing";
    const uploadable = pending.filter((item) => item.refusal === null);
    const count = uploadable.length === 1 ? "1 PDF" : `${uploadable.length} PDFs`;

    function add(files: File[]) {
        setPending((items) => {
            const fresh = files.filter(
                (file) => !items.some((item) => isSameFile(item.file, file)),
            );
            if (items.length + fresh.length > MAX_FILES_PER_DROP) {
                setRefusal(tooManyFiles(items.length + fresh.length));
                return items;
            }

            setRefusal(null);
            return [...items, ...fresh.map((file) => queued(file, maxBytes))];
        });
    }

    function remove(id: string) {
        setRefusal(null);
        setPending((items) => items.filter((item) => item.id !== id));
    }

    function change(id: string, update: Partial<PendingUpload>) {
        setPending((items) =>
            items.map((item) => (item.id === id ? { ...item, ...update } : item)),
        );
    }

    async function uploadAll() {
        // Files that can't be uploaded are left out, so the list shows only what's being sent.
        setPending(uploadable);
        setPhase("uploading");

        let allUploaded = true;
        for (const item of uploadable) {
            change(item.id, { status: "uploading" });
            try {
                const key = await uploadDocument(item.file, folderIds, (progress) =>
                    change(item.id, { progress }),
                );
                change(item.id, { status: "uploaded", progress: 100 });
                onUploaded?.(key);
            } catch (err) {
                change(item.id, {
                    status: "failed",
                    error: err instanceof Error ? err.message : "Something went wrong.",
                });
                allUploaded = false;
            }
        }

        setPhase("finished");
        // A failure keeps the drawer open, to show why.
        if (allUploaded) window.setTimeout(() => onFinished?.(), FINISHED_PAUSE_MS);
    }

    return (
        <Stack gap="md">
            <FileDropZone
                p="lg"
                disabled={started}
                maxFiles={MAX_FILES_PER_DROP}
                onFiles={add}
                onRefuse={setRefusal}
            >
                {(dragging) => (
                    <Stack gap="md" align="center" ta="center">
                        <IconCloudUpload size={36} stroke={1.5} />
                        <div>
                            <Text fw={600}>{dragging ? "Drop to add them" : "Drag PDFs here"}</Text>
                            <Text size="xs" c="dimmed">
                                Up to {MAX_FILES_PER_DROP} at a time, {formatBytes(maxBytes)} each.
                                Or choose them from your computer.
                            </Text>
                        </div>

                        <FileButton multiple onChange={add} accept="application/pdf,.pdf">
                            {(buttonProps) => (
                                <Button
                                    {...buttonProps}
                                    leftSection={<IconFile size={16} />}
                                    variant="light"
                                    disabled={started}
                                >
                                    Choose PDFs
                                </Button>
                            )}
                        </FileButton>

                        {pending.length > 0 && (
                            <Stack gap="sm" w="100%" ta="left">
                                {pending.map((item) => (
                                    <PendingRow
                                        key={item.id}
                                        item={item}
                                        removable={!started}
                                        onRemove={() => remove(item.id)}
                                    />
                                ))}
                            </Stack>
                        )}
                    </Stack>
                )}
            </FileDropZone>

            {folders.length > 0 && (
                <Checkbox.Group
                    label="Add to folders"
                    description="Everyone who can see a folder can see and download what's in it."
                    value={folderIds}
                    onChange={setFolderIds}
                >
                    <Stack gap="xs" mt="xs" mah={180} style={{ overflowY: "auto" }}>
                        {folders.map((folder) => (
                            <Checkbox
                                key={folder.id}
                                value={folder.id}
                                label={folder.name}
                                disabled={started}
                            />
                        ))}
                    </Stack>
                </Checkbox.Group>
            )}

            {refusal && (
                <Alert color="red" title="Not added">
                    {refusal}
                </Alert>
            )}

            {phase === "finished" && pending.every((item) => item.status === "uploaded") && (
                <Alert color="green" icon={<IconCheck size={16} />} title="Uploaded">
                    They're being checked, and appear in your documents once they're ready.
                </Alert>
            )}

            {phase !== "finished" && (
                <Button
                    leftSection={<IconCloudUpload size={16} />}
                    onClick={() => void uploadAll()}
                    disabled={uploadable.length === 0}
                    loading={phase === "uploading"}
                >
                    {uploadable.length === 0 ? "Upload" : `Upload ${count}`}
                </Button>
            )}
        </Stack>
    );
}

function PendingRow({
    item,
    removable,
    onRemove,
}: {
    item: PendingUpload;
    removable: boolean;
    onRemove: () => void;
}) {
    const detail =
        item.status === "uploading"
            ? `${item.progress}%`
            : item.status === "uploaded"
              ? "Uploaded"
              : formatBytes(item.file.size);
    const problem = item.refusal ?? item.error;

    return (
        <Stack gap={4}>
            <Group justify="space-between" wrap="nowrap" gap="xs">
                <Group gap={6} wrap="nowrap" miw={0}>
                    {item.status === "uploaded" ? (
                        <IconCheck size={14} color="var(--mantine-color-green-6)" />
                    ) : problem ? (
                        <IconAlertCircle size={14} color="var(--mantine-color-red-6)" />
                    ) : (
                        <IconFile size={14} />
                    )}
                    <Text size="sm" truncate td={item.refusal ? "line-through" : undefined}>
                        {item.file.name}
                    </Text>
                </Group>
                <Group gap={4} wrap="nowrap" style={{ flexShrink: 0 }}>
                    <Text size="xs" c="dimmed">
                        {detail}
                    </Text>
                    {removable && (
                        <ActionIcon
                            variant="subtle"
                            color="gray"
                            size="sm"
                            aria-label={`Remove ${item.file.name}`}
                            onClick={onRemove}
                        >
                            <IconX size={14} />
                        </ActionIcon>
                    )}
                </Group>
            </Group>
            {item.status === "uploading" && <Progress value={item.progress} animated size="sm" />}
            {problem && (
                <Text size="xs" c="red">
                    {item.refusal ? `${item.refusal} It won't be uploaded.` : problem}
                </Text>
            )}
        </Stack>
    );
}

/**
 * Lets PDFs be dropped anywhere on the page, covering it while a file is dragged over. Dropped
 * files go to `onFiles`, which opens the upload drawer with them listed, ready to confirm.
 */
export function DocumentDropTarget({
    disabled = false,
    onFiles,
}: {
    /** Off while another drop zone, such as the upload drawer's, is showing. */
    disabled?: boolean;
    onFiles: (files: File[]) => void;
}) {
    const [dragging, setDragging] = useState(false);
    const latest = useRef({ disabled, onFiles });
    latest.current = { disabled, onFiles };

    useEffect(() => {
        // dragenter and dragleave fire for every element the drag crosses, so count them.
        let depth = 0;

        const enter = (event: DragEvent) => {
            if (!carriesFiles(event) || latest.current.disabled) return;
            depth += 1;
            setDragging(true);
        };
        const leave = (event: DragEvent) => {
            if (!carriesFiles(event)) return;
            depth = Math.max(0, depth - 1);
            if (depth === 0) setDragging(false);
        };
        const over = (event: DragEvent) => {
            if (!carriesFiles(event)) return;
            // Without this the browser opens a file dropped anywhere, leaving the app.
            event.preventDefault();
            // While disabled, another drop zone decides what a drop over it does.
            if (event.dataTransfer && !latest.current.disabled) {
                event.dataTransfer.dropEffect = "copy";
            }
        };
        const drop = (event: DragEvent) => {
            if (!carriesFiles(event)) return;
            event.preventDefault();
            depth = 0;
            setDragging(false);

            const files = Array.from(event.dataTransfer?.files ?? []);
            if (latest.current.disabled || files.length === 0) return;

            latest.current.onFiles(files);
        };

        window.addEventListener("dragenter", enter);
        window.addEventListener("dragleave", leave);
        window.addEventListener("dragover", over);
        window.addEventListener("drop", drop);

        return () => {
            window.removeEventListener("dragenter", enter);
            window.removeEventListener("dragleave", leave);
            window.removeEventListener("dragover", over);
            window.removeEventListener("drop", drop);
        };
    }, []);

    if (!dragging) return null;

    return (
        <Overlay
            fixed
            zIndex={300}
            backgroundOpacity={0.6}
            blur={2}
            center
            style={{ pointerEvents: "none" }}
        >
            <Paper withBorder radius="md" p="xl" style={{ borderStyle: "dashed", borderWidth: 2 }}>
                <Stack align="center" gap="xs">
                    <IconCloudUpload size={40} stroke={1.5} />
                    <Text fw={600}>Drop PDFs to upload them</Text>
                    <Text size="xs" c="dimmed">
                        You'll see them listed before anything is uploaded.
                    </Text>
                </Stack>
            </Paper>
        </Overlay>
    );
}
