import { useSyncExternalStore } from "react";
import i18n from "@/i18n";
import { api, JSON_HEADERS } from "@/lib/api";

/**
 * Uploads in progress, kept outside React so they carry on while people move between pages: the
 * upload drawer queues them and closes, and the tray in the app layout shows how they're going.
 */
export interface TrayUpload {
    id: string;
    file: File;
    folderIds: string[];
    status: "pending" | "uploading" | "uploaded" | "failed";
    progress: number;
    error?: string;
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
async function uploadDocument(
    file: File,
    folderIds: string[],
    onProgress: (progress: number) => void,
): Promise<string> {
    const { data: upload, error } = await api.POST("/documents/upload/start", {
        headers: JSON_HEADERS,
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

let uploads: TrayUpload[] = [];
const listeners = new Set<() => void>();
const uploadedListeners = new Set<() => void>();
let running = false;

function emit() {
    for (const listener of listeners) listener();
}

function change(id: string, update: Partial<TrayUpload>) {
    uploads = uploads.map((upload) => (upload.id === id ? { ...upload, ...update } : upload));
    emit();
}

export const isActive = (upload: TrayUpload) =>
    upload.status === "pending" || upload.status === "uploading";

/** Sends queued uploads one at a time, in the order they were queued. */
async function run() {
    if (running) return;
    running = true;

    for (
        let next = uploads.find((upload) => upload.status === "pending");
        next;
        next = uploads.find((upload) => upload.status === "pending")
    ) {
        const { id, file, folderIds } = next;
        change(id, { status: "uploading", progress: 0, error: undefined });
        try {
            // Storage reports progress far more often than the whole percentage it's shown as moves.
            await uploadDocument(file, folderIds, (progress) => {
                if (uploads.find((upload) => upload.id === id)?.progress !== progress) {
                    change(id, { progress });
                }
            });
            change(id, { status: "uploaded", progress: 100 });
            for (const listener of uploadedListeners) listener();
        } catch (error) {
            change(id, {
                status: "failed",
                error: error instanceof Error ? error.message : i18n.t("documents:uploader.failed"),
            });
        }
    }

    running = false;
}

/** Uploads `files`, adding each to `folderIds`, after any already under way. */
export function queueUploads(files: File[], folderIds: string[]) {
    uploads = [
        ...uploads,
        ...files.map((file) => ({
            id: crypto.randomUUID(),
            file,
            folderIds,
            status: "pending" as const,
            progress: 0,
        })),
    ];
    emit();
    void run();
}

/** Sends a failed upload again. */
export function retryUpload(id: string) {
    change(id, { status: "pending", progress: 0, error: undefined });
    void run();
}

/** Takes finished and failed uploads off the tray, leaving any still under way. */
export function clearFinishedUploads() {
    uploads = uploads.filter(isActive);
    emit();
}

/** Calls `listener` as each upload reaches storage; returns what stops it. */
export function onUploaded(listener: () => void) {
    uploadedListeners.add(listener);
    return () => {
        uploadedListeners.delete(listener);
    };
}

function subscribe(listener: () => void) {
    listeners.add(listener);
    return () => {
        listeners.delete(listener);
    };
}

/** The uploads on the tray, kept current. */
export function useUploads() {
    return useSyncExternalStore(
        subscribe,
        () => uploads,
        () => uploads,
    );
}

// Moving around the app keeps uploads going; closing or reloading the tab would cut them off.
if (typeof window !== "undefined") {
    window.addEventListener("beforeunload", (event) => {
        if (uploads.some(isActive)) event.preventDefault();
    });
}

/** The server's message from a failed `api` call, or `fallback` when it sent none. */
export function errorMessage(error: unknown, fallback: string): string {
    const message = (error as { message?: unknown } | undefined)?.message;
    return typeof message === "string" ? message : fallback;
}

/** Sends `file` straight to storage with the upload link the server signed for it. */
export async function putToStorage(
    upload: { url: string; method: string; headers: Record<string, string> },
    file: File,
    failed: (status: number) => string,
) {
    const response = await fetch(upload.url, {
        method: upload.method,
        headers: upload.headers,
        body: file,
    });

    if (!response.ok) throw new Error(failed(response.status));
}
