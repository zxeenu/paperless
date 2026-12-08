import { Alert, Button, FileInput, Group, Paper, Progress, Stack, Text } from "@mantine/core";
import { IconCheck, IconCloudUpload, IconFile } from "@tabler/icons-react";
import { useState } from "react";
import { api } from "@/lib/api";

interface DocumentUploadProps {
    /** The largest PDF the platform accepts. */
    maxBytes: number;
    onUploaded?: (key: string) => void;
}

/** Why the file can't be uploaded, if it can't. The server checks again, and checks the PDF itself once it arrives. */
function fileRefusal(file: File, maxBytes: number): string | null {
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

export default function DocumentUpload({ maxBytes, onUploaded }: DocumentUploadProps) {
    const [file, setFile] = useState<File | null>(null);
    const [uploading, setUploading] = useState(false);
    const [progress, setProgress] = useState(0);
    const [error, setError] = useState<string | null>(null);
    const [uploaded, setUploaded] = useState(false);

    async function handleUpload() {
        if (!file) return;

        const refusal = fileRefusal(file, maxBytes);
        if (refusal) {
            setError(refusal);
            return;
        }

        setUploading(true);
        setProgress(0);
        setError(null);
        setUploaded(false);

        try {
            const { data: upload, error } = await api.POST("/documents/upload/start", {
                headers: {
                    Accept: "application/json",
                    "X-Requested-With": "XMLHttpRequest",
                },
                body: {
                    original_filename: file.name,
                    content_type: file.type || "application/octet-stream",
                    size_bytes: file.size,
                },
            });

            if (error) {
                throw new Error(
                    "message" in error ? String(error.message) : "Could not start the upload.",
                );
            }

            if (!upload) {
                throw new Error("Could not generate an upload link.");
            }

            await uploadFile({
                url: upload.url,
                method: upload.method,
                headers: upload.headers,
                file,
                onProgress: setProgress,
            });

            setUploaded(true);
            setFile(null);

            onUploaded?.(upload.key);
        } catch (err) {
            setError(err instanceof Error ? err.message : "Something went wrong.");
        } finally {
            setUploading(false);
        }
    }

    return (
        <Paper withBorder radius="md" p="lg">
            <Stack gap="md">
                <Group gap="sm">
                    <IconCloudUpload size={24} />
                    <div>
                        <Text fw={600}>Upload document</Text>
                        <Text size="xs" c="dimmed">
                            Select a document to upload to Paperless.
                        </Text>
                    </div>
                </Group>

                <FileInput
                    label="Document"
                    placeholder="Choose a PDF"
                    description={`PDF, up to ${formatBytes(maxBytes)}`}
                    accept="application/pdf,.pdf"
                    leftSection={<IconFile size={16} />}
                    value={file}
                    onChange={(value) => {
                        setFile(value);
                        setUploaded(false);
                        setError(value && fileRefusal(value, maxBytes));
                    }}
                    disabled={uploading}
                    clearable
                />

                {file && (
                    <Group justify="space-between">
                        <Text size="sm" c="dimmed">
                            {file.name}
                        </Text>
                        <Text size="sm" c="dimmed">
                            {formatBytes(file.size)}
                        </Text>
                    </Group>
                )}

                {uploading && (
                    <Stack gap={4}>
                        <Progress value={progress} animated />
                        <Text size="xs" c="dimmed" ta="right">
                            {progress}% uploaded
                        </Text>
                    </Stack>
                )}

                {error && (
                    <Alert color="red" title="Upload failed">
                        {error}
                    </Alert>
                )}

                {uploaded && (
                    <Alert color="green" icon={<IconCheck size={16} />} title="Upload complete">
                        It's being checked, and appears in your documents once it's ready.
                    </Alert>
                )}

                <Button
                    leftSection={<IconCloudUpload size={16} />}
                    onClick={handleUpload}
                    disabled={!file || uploading || fileRefusal(file, maxBytes) !== null}
                    loading={uploading}
                >
                    Upload document
                </Button>
            </Stack>
        </Paper>
    );
}
