import { Link, usePage } from "@inertiajs/react";
import {
    ActionIcon,
    Anchor,
    Box,
    Button,
    FloatingWindow,
    Group,
    Paper,
    Progress,
    ScrollArea,
    Stack,
    Text,
    Tooltip,
    useDirection,
} from "@mantine/core";
import { useMediaQuery } from "@mantine/hooks";
import {
    IconAlertCircle,
    IconCheck,
    IconChevronDown,
    IconChevronUp,
    IconCloudUpload,
    IconFile,
    IconGripVertical,
    IconX,
} from "@tabler/icons-react";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes } from "@/lib/format";
import {
    clearFinishedUploads,
    isActive,
    retryUpload,
    type TrayUpload,
    useUploads,
} from "@/lib/uploads";
import { url } from "@/lib/url";

function UploadRow({ upload }: { upload: TrayUpload }) {
    const { t } = useTranslation("documents");
    const detail =
        upload.status === "uploading"
            ? `${upload.progress}%`
            : upload.status === "uploaded"
              ? t("uploader.uploaded")
              : upload.status === "pending"
                ? t("tray.waiting")
                : formatBytes(upload.file.size);

    return (
        <Stack gap={4}>
            <Group justify="space-between" wrap="nowrap" gap="xs">
                <Group gap={6} wrap="nowrap" miw={0}>
                    {upload.status === "uploaded" ? (
                        <IconCheck size={14} color="var(--mantine-color-green-6)" />
                    ) : upload.status === "failed" ? (
                        <IconAlertCircle size={14} color="var(--mantine-color-red-6)" />
                    ) : (
                        <IconFile size={14} />
                    )}
                    <Text size="sm" truncate>
                        {upload.file.name}
                    </Text>
                </Group>
                <Text size="xs" c="dimmed" style={{ flexShrink: 0 }}>
                    {detail}
                </Text>
            </Group>
            {upload.status === "uploading" && (
                <Progress value={upload.progress} animated size="sm" />
            )}
            {upload.status === "failed" && (
                <Group justify="space-between" wrap="nowrap" gap="xs">
                    <Text size="xs" c="red">
                        {upload.error}
                    </Text>
                    <Button
                        size="compact-xs"
                        variant="default"
                        onClick={() => retryUpload(upload.id)}
                    >
                        {t("tray.retry")}
                    </Button>
                </Group>
            )}
        </Stack>
    );
}

/**
 * What's uploading, in a small window that stays put while people move around the app: dragged
 * anywhere by its title bar on larger screens, docked along the bottom on phones. Folded to its
 * title bar, it still says how far along it is. Closed once nothing is left to send.
 */
export default function UploadTray() {
    const { t } = useTranslation("documents");
    const uploads = useUploads();
    const { url: currentUrl } = usePage();
    const { dir } = useDirection();
    const phone = useMediaQuery("(max-width: 48em)");
    const [folded, setFolded] = useState(false);

    if (uploads.length === 0) return null;

    const active = uploads.filter(isActive).length;
    const uploaded = uploads.filter((upload) => upload.status === "uploaded").length;
    const failed = uploads.filter((upload) => upload.status === "failed").length;
    const progress =
        uploads.reduce(
            (sum, upload) => sum + (upload.status === "uploaded" ? 100 : upload.progress),
            0,
        ) / uploads.length;
    const documentsUrl = url.GET("/documents");
    const onDocuments = currentUrl.split(/[?#]/)[0] === documentsUrl;

    const title =
        active > 0
            ? t("tray.uploading", { done: uploaded, count: uploads.length })
            : failed > 0
              ? t("tray.failed", { count: failed })
              : t("tray.uploaded", { count: uploaded });

    const header = (
        <Group
            data-upload-tray-handle
            justify="space-between"
            wrap="nowrap"
            gap="xs"
            px="sm"
            py={8}
            style={{ cursor: phone ? undefined : "grab", userSelect: "none" }}
        >
            <Group gap={8} wrap="nowrap" miw={0}>
                {!phone && <IconGripVertical size={16} color="var(--mantine-color-dimmed)" />}
                {failed > 0 && active === 0 ? (
                    <IconAlertCircle size={18} color="var(--mantine-color-red-6)" />
                ) : active === 0 ? (
                    <IconCheck size={18} color="var(--mantine-color-green-6)" />
                ) : (
                    <IconCloudUpload size={18} />
                )}
                <Text size="sm" fw={600} truncate aria-live="polite">
                    {title}
                </Text>
            </Group>
            <Group gap={2} wrap="nowrap">
                <Tooltip label={folded ? t("tray.unfold") : t("tray.fold")}>
                    <ActionIcon
                        variant="subtle"
                        color="gray"
                        aria-label={folded ? t("tray.unfold") : t("tray.fold")}
                        aria-expanded={!folded}
                        onClick={() => setFolded((value) => !value)}
                    >
                        {folded ? <IconChevronUp size={16} /> : <IconChevronDown size={16} />}
                    </ActionIcon>
                </Tooltip>
                <Tooltip label={active > 0 ? t("tray.stillUploading") : t("tray.close")}>
                    <ActionIcon
                        variant="subtle"
                        color="gray"
                        aria-label={t("tray.close")}
                        // Disabled this way rather than with `disabled`, so the tooltip still says why.
                        data-disabled={active > 0 || undefined}
                        onClick={() => {
                            if (active === 0) clearFinishedUploads();
                        }}
                    >
                        <IconX size={16} />
                    </ActionIcon>
                </Tooltip>
            </Group>
        </Group>
    );

    const body: ReactNode = (
        <>
            {/* A thin bar under the title, so a folded tray still shows how far along it is. */}
            <Progress
                value={progress}
                size={3}
                radius={0}
                color={failed > 0 && active === 0 ? "red" : undefined}
                aria-hidden
            />
            {!folded && (
                <Stack gap="sm" p="sm">
                    <ScrollArea.Autosize mah={phone ? 180 : 260}>
                        <Stack gap="sm">
                            {uploads.map((upload) => (
                                <UploadRow key={upload.id} upload={upload} />
                            ))}
                        </Stack>
                    </ScrollArea.Autosize>
                    {active === 0 && uploaded > 0 && (
                        <Text size="xs" c="dimmed">
                            {t("uploader.uploadedBody")}{" "}
                            {!onDocuments && (
                                <Anchor component={Link} href={documentsUrl} size="xs">
                                    {t("tray.openDocuments")}
                                </Anchor>
                            )}
                        </Text>
                    )}
                </Stack>
            )}
        </>
    );

    if (phone) {
        return (
            <Paper
                role="region"
                aria-label={t("tray.label")}
                withBorder
                shadow="lg"
                radius={0}
                pos="fixed"
                bottom={0}
                left={0}
                right={0}
                style={{ zIndex: 250, borderInline: 0, borderBottom: 0 }}
            >
                {header}
                {body}
            </Paper>
        );
    }

    return (
        <FloatingWindow
            role="region"
            aria-label={t("tray.label")}
            key={dir}
            initialPosition={dir === "rtl" ? { bottom: 24, left: 24 } : { bottom: 24, right: 24 }}
            constrainToViewport
            constrainOffset={12}
            dragHandleSelector="[data-upload-tray-handle]"
            excludeDragHandleSelector="button"
            zIndex={250}
            w={360}
            withBorder
            shadow="lg"
            radius="md"
            style={{ overflow: "hidden" }}
        >
            <Box>
                {header}
                {body}
            </Box>
        </FloatingWindow>
    );
}
