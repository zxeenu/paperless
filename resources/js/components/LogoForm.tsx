import { router, useForm } from "@inertiajs/react";
import { Button, FileInput, Group, Image, Stack, Text } from "@mantine/core";
import { IconPhoto } from "@tabler/icons-react";
import type { FormEvent } from "react";

interface LogoFormProps {
    /** Where the current logo is served, if there is one. */
    logoUrl: string | null | undefined;
    /** Takes a `POST` to upload a logo and a `DELETE` to remove it. */
    action: string;
    organizationName: string;
    onDone?: () => void;
}

/** Shows an organization's logo and replaces or removes it. The server checks the file. */
export default function LogoForm({ logoUrl, action, organizationName, onDone }: LogoFormProps) {
    const { data, setData, post, processing, errors, reset } = useForm<{ logo: File | null }>({
        logo: null,
    });

    function upload(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        post(action, {
            forceFormData: true,
            preserveScroll: true,
            onSuccess: () => {
                reset();
                onDone?.();
            },
        });
    }

    function remove() {
        router.delete(action, { preserveScroll: true, onSuccess: () => onDone?.() });
    }

    return (
        <form onSubmit={upload}>
            <Stack gap="md">
                {logoUrl ? (
                    <Image
                        src={logoUrl}
                        alt={`${organizationName} logo`}
                        h={64}
                        w="auto"
                        fit="contain"
                    />
                ) : (
                    <Text size="sm" c="dimmed">
                        No logo yet.
                    </Text>
                )}

                <FileInput
                    label="New logo"
                    description="A PNG, JPEG, GIF, WebP or BMP image of 1 MB or less."
                    placeholder="Choose an image"
                    accept="image/png,image/jpeg,image/gif,image/webp,image/bmp"
                    leftSection={<IconPhoto size={16} />}
                    clearable
                    value={data.logo}
                    onChange={(file) => setData("logo", file)}
                    error={errors.logo}
                />

                <Group justify="flex-end">
                    {logoUrl && (
                        <Button variant="subtle" color="red" size="sm" onClick={remove}>
                            Remove logo
                        </Button>
                    )}
                    <Button type="submit" size="sm" loading={processing} disabled={!data.logo}>
                        Upload logo
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}
