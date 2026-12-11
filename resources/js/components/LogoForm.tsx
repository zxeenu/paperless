import { router } from "@inertiajs/react";
import { useEchoPresence } from "@laravel/echo-react";
import { Button, FileButton, Group, Image, Loader, Stack, Text } from "@mantine/core";
import { IconPhoto, IconUpload } from "@tabler/icons-react";
import { useEffect, useState } from "react";
import FileDropZone from "@/components/FileDropZone";
import { useSharedPageProps } from "@/hooks/use-shared-page-props";
import { api } from "@/lib/api";
import { checkImageSize, IMAGE_SIZE_LIMIT } from "@/lib/images";

interface LogoFormProps {
    /** Where the current logo is served, if there is one. */
    logoUrl: string | null | undefined;
    /** The organization, when a platform admin changes it; the current organization otherwise. */
    tenantId?: string;
    organizationName: string;
    onDone?: () => void;
}

const ACCEPTED_TYPES = ["image/png", "image/jpeg", "image/gif", "image/webp", "image/bmp"];
const MAX_LOGO_BYTES = 1024 * 1024;

/** How long to wait for the server's verdict before letting the user try again. */
const PROCESSING_TIMEOUT_MS = 30_000;

type UploadState = "idle" | "uploading" | "processing";

const jsonHeaders = { Accept: "application/json", "X-Requested-With": "XMLHttpRequest" };

/** Asks for somewhere to upload the logo, then sends it straight to storage. */
async function uploadLogo(file: File, tenantId: string | undefined) {
    // Checked here for a quick answer; the server checks the file's contents either way.
    if (!ACCEPTED_TYPES.includes(file.type)) {
        throw new Error("Logos must be PNG, JPEG, GIF, WebP or BMP images.");
    }
    if (file.size === 0) throw new Error("The image is empty.");
    if (file.size > MAX_LOGO_BYTES) throw new Error("Logos can be at most 1 MB.");
    await checkImageSize(file, "The logo");

    const body = { content_type: file.type, size_bytes: file.size };
    const { data: upload, error } = tenantId
        ? await api.POST("/platform/tenants/{tenant}/logo", {
              params: { path: { tenant: tenantId } },
              headers: jsonHeaders,
              body,
          })
        : await api.POST("/organization/logo", { headers: jsonHeaders, body });

    if (error || !upload) {
        const message = (error as { message?: unknown } | undefined)?.message;
        throw new Error(typeof message === "string" ? message : "The logo couldn't be uploaded.");
    }

    const response = await fetch(upload.url, {
        method: upload.method,
        headers: upload.headers,
        body: file,
    });

    if (!response.ok) {
        throw new Error(`Storage upload failed (${response.status}).`);
    }
}

/** Hears when the server has checked an uploaded logo. */
function LogoProcessedListener({
    userId,
    onProcessed,
}: {
    userId: string;
    onProcessed: (saved: boolean, reason: string | null) => void;
}) {
    useEchoPresence<{ saved: boolean; reason: string | null }>(
        `users.${userId}`,
        ".LogoProcessed",
        (event) => onProcessed(event.saved, event.reason),
    );

    return null;
}

/** Shows an organization's logo and replaces or removes it. The server checks the file. */
export default function LogoForm({ logoUrl, tenantId, organizationName, onDone }: LogoFormProps) {
    const { user_id: userId } = useSharedPageProps();
    const [state, setState] = useState<UploadState>("idle");
    const [error, setError] = useState<string | null>(null);
    const [notice, setNotice] = useState<string | null>(null);
    const busy = state !== "idle";
    const logoPath = tenantId ? `/platform/tenants/${tenantId}/logo` : "/organization/logo";

    useEffect(() => {
        if (state !== "processing") return;

        const timer = window.setTimeout(() => {
            // Still listening: the answer updates the logo whenever it comes.
            setState("idle");
            setNotice(
                "The logo is still being checked for viruses. It appears here once it's done.",
            );
        }, PROCESSING_TIMEOUT_MS);

        return () => window.clearTimeout(timer);
    }, [state]);

    async function upload(file: File) {
        setState("uploading");
        setError(null);
        setNotice(null);

        try {
            await uploadLogo(file, tenantId);
            setState("processing");
        } catch (caught) {
            setState("idle");
            setError(caught instanceof Error ? caught.message : "The logo couldn't be uploaded.");
        }
    }

    function processed(saved: boolean, reason: string | null) {
        setState("idle");
        setNotice(null);

        // A rejection arrives as an error notification too; the text keeps it in view.
        if (saved) {
            router.reload({ onSuccess: () => onDone?.() });
        } else {
            setError(reason ?? "The logo wasn't saved.");
        }
    }

    function remove() {
        router.delete(logoPath, { preserveScroll: true, onSuccess: () => onDone?.() });
    }

    return (
        <Stack gap="md">
            {userId && <LogoProcessedListener userId={userId} onProcessed={processed} />}

            <FileDropZone
                p="md"
                disabled={busy}
                onFiles={([logo]) => void upload(logo)}
                onRefuse={setError}
            >
                {(dragging) => (
                    <Stack align="center" gap="xs" ta="center">
                        {dragging ? (
                            <IconUpload size={32} stroke={1.5} />
                        ) : busy ? (
                            <Loader size="sm" />
                        ) : logoUrl ? (
                            <Image
                                src={logoUrl}
                                alt={`${organizationName} logo`}
                                h={64}
                                w="auto"
                                fit="contain"
                            />
                        ) : (
                            <IconPhoto size={32} stroke={1.5} color="gray" />
                        )}

                        <Text size="sm" fw={500}>
                            {dragging
                                ? "Drop to use it as the logo"
                                : state === "uploading"
                                  ? "Uploading the logo…"
                                  : state === "processing"
                                    ? "Checking the logo…"
                                    : logoUrl
                                      ? "Drag an image here to replace the logo"
                                      : "Drag an image here to add a logo"}
                        </Text>
                        <Text size="xs" c="dimmed">
                            A PNG, JPEG, GIF, WebP or BMP image of 1 MB or less, {IMAGE_SIZE_LIMIT}.
                        </Text>
                    </Stack>
                )}
            </FileDropZone>

            {error && (
                <Text size="sm" c="red">
                    {error}
                </Text>
            )}
            {notice && (
                <Text size="sm" c="dimmed">
                    {notice}
                </Text>
            )}

            <Group justify="flex-end">
                {logoUrl && (
                    <Button variant="subtle" color="red" size="sm" onClick={remove} disabled={busy}>
                        Remove logo
                    </Button>
                )}
                <FileButton
                    onChange={(file) => file && void upload(file)}
                    accept={ACCEPTED_TYPES.join(",")}
                >
                    {(props) => (
                        <Button
                            {...props}
                            size="sm"
                            leftSection={<IconPhoto size={16} />}
                            loading={busy}
                        >
                            {logoUrl ? "Choose a new logo" : "Choose a logo"}
                        </Button>
                    )}
                </FileButton>
            </Group>
        </Stack>
    );
}
