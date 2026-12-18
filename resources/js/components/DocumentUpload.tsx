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
import { useTranslation } from "react-i18next";
import FileDropZone, { carriesFiles } from "@/components/FileDropZone";
import i18n from "@/i18n";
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
        return i18n.t("documents:uploader.notPdf");
    }
    if (file.size === 0) return i18n.t("documents:uploader.empty");
    if (file.size > maxBytes) {
        return i18n.t("documents:uploader.tooLarge", { size: formatBytes(maxBytes) });
    }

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
                reject(
                    new Error(i18n.t("documents:uploader.storageFailed", { status: xhr.status })),
                );
            }
        };

        xhr.onerror = () => reject(new Error(i18n.t("documents:uploader.networkError")));
        xhr.onabort = () => reject(new Error(i18n.t("documents:uploader.cancelled")));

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
        throw new Error(
            "message" in error ? String(error.message) : i18n.t("documents:uploader.startFailed"),
        );
    }

    if (!upload) {
        throw new Error(i18n.t("documents:uploader.linkFailed"));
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
    return i18n.t("documents:uploader.tooMany", { max: MAX_FILES_PER_DROP, count });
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
    const { t } = useTranslation("documents");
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
                    error: err instanceof Error ? err.message : t("uploader.failed"),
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
                            <Text fw={600}>
                                {dragging ? t("uploader.dropToAdd") : t("uploader.dragHere")}
                            </Text>
                            <Text size="xs" c="dimmed">
                                {t("uploader.limits", {
                                    max: MAX_FILES_PER_DROP,
                                    size: formatBytes(maxBytes),
                                })}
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
                                    {t("uploader.choose")}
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
                    label={t("uploader.foldersLabel")}
                    description={t("uploader.foldersDescription")}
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
                <Alert color="red" title={t("uploader.notAdded")}>
                    {refusal}
                </Alert>
            )}

            {phase === "finished" && pending.every((item) => item.status === "uploaded") && (
                <Alert
                    color="green"
                    icon={<IconCheck size={16} />}
                    title={t("uploader.uploadedTitle")}
                >
                    {t("uploader.uploadedBody")}
                </Alert>
            )}

            {phase !== "finished" && (
                <Button
                    leftSection={<IconCloudUpload size={16} />}
                    onClick={() => void uploadAll()}
                    disabled={uploadable.length === 0}
                    loading={phase === "uploading"}
                >
                    {uploadable.length === 0
                        ? t("uploader.submit")
                        : t("uploader.submitCount", { count: uploadable.length })}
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
    const { t } = useTranslation("documents");
    const detail =
        item.status === "uploading"
            ? `${item.progress}%`
            : item.status === "uploaded"
              ? t("uploader.uploaded")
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
                            aria-label={t("uploader.remove", { name: item.file.name })}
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
                    {item.refusal ? t("uploader.wontUpload", { reason: item.refusal }) : problem}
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
    const { t } = useTranslation("documents");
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
                    <Text fw={600}>{t("uploader.dropOnPage")}</Text>
                    <Text size="xs" c="dimmed">
                        {t("uploader.dropOnPageHint")}
                    </Text>
                </Stack>
            </Paper>
        </Overlay>
    );
}
