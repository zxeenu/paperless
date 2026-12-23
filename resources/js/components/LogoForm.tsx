import { router } from "@inertiajs/react";
import { Button, FileButton, Group, Image, Loader, Stack, Text } from "@mantine/core";
import { IconPhoto, IconUpload } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import FileDropZone from "@/components/FileDropZone";
import { useProcessedUpload } from "@/hooks/use-processed-upload";
import i18n from "@/i18n";
import { api, JSON_HEADERS } from "@/lib/api";
import { checkImageSize, imageSizeLimit } from "@/lib/images";
import { errorMessage, putToStorage } from "@/lib/uploads";
import { url } from "@/lib/url";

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

/** Asks for somewhere to upload the logo, then sends it straight to storage. */
async function uploadLogo(file: File, tenantId: string | undefined) {
    // Checked here for a quick answer; the server checks the file's contents either way.
    if (!ACCEPTED_TYPES.includes(file.type)) {
        throw new Error(i18n.t("organization:logoForm.logosMustBePng"));
    }
    if (file.size === 0) throw new Error(i18n.t("organization:logoForm.theImageIsEmpty"));
    if (file.size > MAX_LOGO_BYTES) throw new Error(i18n.t("organization:logoForm.logosCanBeAt"));
    await checkImageSize(file, i18n.t("organization:logoForm.theLogo"));

    const body = { content_type: file.type, size_bytes: file.size };
    const { data: upload, error } = tenantId
        ? await api.POST("/platform/tenants/{tenant}/logo", {
              params: { path: { tenant: tenantId } },
              headers: JSON_HEADERS,
              body,
          })
        : await api.POST("/organization/logo", { headers: JSON_HEADERS, body });

    if (error || !upload) {
        throw new Error(errorMessage(error, i18n.t("organization:logoForm.theLogoCouldnT")));
    }

    await putToStorage(upload, file, (status) =>
        i18n.t("organization:logoForm.storageUploadFailed", { status }),
    );
}

/** Shows an organization's logo and replaces or removes it. The server checks the file. */
export default function LogoForm({ logoUrl, tenantId, organizationName, onDone }: LogoFormProps) {
    const { t } = useTranslation("organization");

    const { state, error, notice, setError, start, listener } = useProcessedUpload({
        event: ".LogoProcessed",
        send: (file) => uploadLogo(file, tenantId),
        failed: t("logoForm.theLogoCouldnT"),
        onSaved: () => router.reload({ onSuccess: () => onDone?.() }),
        rejected: t("logoForm.theLogoWasnT"),
        stillChecking: t("logoForm.theLogoIsStill"),
    });
    const busy = state !== "idle";
    const logoPath = tenantId
        ? url.DELETE("/platform/tenants/{tenant}/logo", { params: { path: { tenant: tenantId } } })
        : url.DELETE("/organization/logo");

    function remove() {
        router.delete(logoPath, { preserveScroll: true, onSuccess: () => onDone?.() });
    }

    return (
        <Stack gap="md">
            {listener}

            <FileDropZone
                p="md"
                disabled={busy}
                onFiles={([logo]) => void start(logo)}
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
                                alt={t("logoForm.logo", { organizationName })}
                                h={64}
                                w="auto"
                                fit="contain"
                            />
                        ) : (
                            <IconPhoto size={32} stroke={1.5} color="gray" />
                        )}

                        <Text size="sm" fw={500}>
                            {dragging
                                ? t("logoForm.dropToUseIt")
                                : state === "uploading"
                                  ? t("logoForm.uploadingTheLogo")
                                  : state === "processing"
                                    ? t("logoForm.checkingTheLogo")
                                    : logoUrl
                                      ? t("logoForm.dragAnImageHere")
                                      : t("logoForm.dragAnImageHere2")}
                        </Text>
                        <Text size="xs" c="dimmed">
                            {t("logoForm.aPngJpegGif", { dimensions: imageSizeLimit() })}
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
                        {t("logoForm.removeLogo")}
                    </Button>
                )}
                <FileButton
                    onChange={(file) => file && void start(file)}
                    accept={ACCEPTED_TYPES.join(",")}
                >
                    {(props) => (
                        <Button
                            {...props}
                            size="sm"
                            leftSection={<IconPhoto size={16} />}
                            loading={busy}
                        >
                            {logoUrl ? t("logoForm.chooseANewLogo") : t("logoForm.chooseALogo")}
                        </Button>
                    )}
                </FileButton>
            </Group>
        </Stack>
    );
}
