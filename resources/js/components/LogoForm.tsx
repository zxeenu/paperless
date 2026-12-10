import { router } from "@inertiajs/react";
import { Button, FileButton, Group, Image, Stack, Text } from "@mantine/core";
import { IconPhoto, IconUpload } from "@tabler/icons-react";
import { useState } from "react";
import FileDropZone from "@/components/FileDropZone";

interface LogoFormProps {
    /** Where the current logo is served, if there is one. */
    logoUrl: string | null | undefined;
    /** Takes a `POST` to upload a logo and a `DELETE` to remove it. */
    action: string;
    organizationName: string;
    onDone?: () => void;
}

const ACCEPTED_TYPES = "image/png,image/jpeg,image/gif,image/webp,image/bmp";

/** Shows an organization's logo and replaces or removes it. The server checks the file. */
export default function LogoForm({ logoUrl, action, organizationName, onDone }: LogoFormProps) {
    const [uploading, setUploading] = useState(false);
    const [error, setError] = useState<string | null>(null);

    function upload(logo: File) {
        setError(null);
        router.post(
            action,
            { logo },
            {
                forceFormData: true,
                preserveScroll: true,
                onStart: () => setUploading(true),
                onFinish: () => setUploading(false),
                onError: (errors) => setError(errors.logo ?? "The logo couldn't be uploaded."),
                onSuccess: () => onDone?.(),
            },
        );
    }

    function remove() {
        router.delete(action, { preserveScroll: true, onSuccess: () => onDone?.() });
    }

    return (
        <Stack gap="md">
            <FileDropZone
                p="md"
                disabled={uploading}
                onFiles={([logo]) => upload(logo)}
                onRefuse={setError}
            >
                {(dragging) => (
                    <Stack align="center" gap="xs" ta="center">
                        {dragging ? (
                            <IconUpload size={32} stroke={1.5} />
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
                                : logoUrl
                                  ? "Drag an image here to replace the logo"
                                  : "Drag an image here to add a logo"}
                        </Text>
                        <Text size="xs" c="dimmed">
                            A PNG, JPEG, GIF, WebP or BMP image of 1 MB or less.
                        </Text>
                    </Stack>
                )}
            </FileDropZone>

            {error && (
                <Text size="sm" c="red">
                    {error}
                </Text>
            )}

            <Group justify="flex-end">
                {logoUrl && (
                    <Button
                        variant="subtle"
                        color="red"
                        size="sm"
                        onClick={remove}
                        disabled={uploading}
                    >
                        Remove logo
                    </Button>
                )}
                <FileButton onChange={(file) => file && upload(file)} accept={ACCEPTED_TYPES}>
                    {(props) => (
                        <Button
                            {...props}
                            size="sm"
                            leftSection={<IconPhoto size={16} />}
                            loading={uploading}
                        >
                            {logoUrl ? "Choose a new logo" : "Choose a logo"}
                        </Button>
                    )}
                </FileButton>
            </Group>
        </Stack>
    );
}
