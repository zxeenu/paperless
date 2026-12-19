import { Link } from "@inertiajs/react";
import {
    Anchor,
    Badge,
    Box,
    Code,
    Divider,
    Group,
    Loader,
    SimpleGrid,
    Stack,
    Text,
    Title,
    Tooltip,
} from "@mantine/core";
import { IconFolder } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { WorkflowStatusBadge } from "@/components/WorkflowBadges";
import WorkflowSummary from "@/components/WorkflowSummary";
import i18n from "@/i18n";
import { api } from "@/lib/api";
import { formatBytes, formatDate } from "@/lib/format";
import { url } from "@/lib/url";

function Property({ label, children }: { label: string; children: ReactNode }) {
    return (
        <Box>
            <Text size="xs" c="dimmed">
                {label}
            </Text>
            <Text size="sm" component="div">
                {children}
            </Text>
        </Box>
    );
}

/** A document's details, the workflows it has been in, and the folders the viewer can see it in. */
export default function DocumentProperties({ documentId }: { documentId: string }) {
    const { t } = useTranslation("documents");
    const { data, error, isPending } = useQuery({
        queryKey: ["document-properties", documentId],
        queryFn: async ({ signal }) => {
            const { data, error } = await api.GET("/documents/{document}/properties", {
                params: { path: { document: documentId } },
                signal,
            });

            if (error || !data) throw new Error(i18n.t("documents:properties.loadFailed"));

            return data;
        },
    });

    if (isPending) {
        return (
            <Group justify="center" py="xl">
                <Loader size="sm" />
            </Group>
        );
    }

    if (error || !data) {
        return (
            <Text size="sm" c="red">
                {error?.message ?? t("properties.loadFailed")}
            </Text>
        );
    }

    return (
        <Stack gap="lg">
            <Stack gap="sm">
                <Title order={5} style={{ overflowWrap: "anywhere" }}>
                    {data.original_filename}
                </Title>
                <SimpleGrid cols={2} spacing="sm">
                    <Property label={t("properties.uploadedBy")}>
                        {data.uploader_name ?? "—"}
                    </Property>
                    <Property label={t("properties.uploaded")}>
                        {formatDate(data.upload_started)}
                    </Property>
                    <Property label={t("properties.size")}>{formatBytes(data.size_bytes)}</Property>
                    <Property label={t("properties.type")}>{data.content_type}</Property>
                </SimpleGrid>
                {data.sha256 && (
                    <Property label={t("properties.sha256")}>
                        <Code style={{ wordBreak: "break-all" }}>{data.sha256}</Code>
                    </Property>
                )}
            </Stack>

            <Divider />

            <Stack gap="sm">
                <Group justify="space-between">
                    <Title order={5}>{t("properties.workflows")}</Title>
                    <Text size="sm" c="dimmed">
                        {t("properties.workflowsTotal", { count: data.workflows.length })}
                    </Text>
                </Group>
                <WorkflowSummary counts={data.workflow_counts} />
                {data.workflows.map((workflow) => (
                    <Group
                        key={workflow.id}
                        justify="space-between"
                        align="flex-start"
                        wrap="nowrap"
                    >
                        <Box style={{ minWidth: 0 }}>
                            {workflow.can_view ? (
                                <Anchor
                                    component={Link}
                                    href={url.GET("/workflows/{document_workflow}/approvals", {
                                        params: { path: { document_workflow: workflow.id } },
                                    })}
                                    size="sm"
                                    style={{ overflowWrap: "anywhere" }}
                                >
                                    {workflow.name}
                                </Anchor>
                            ) : (
                                <Text size="sm" style={{ overflowWrap: "anywhere" }}>
                                    {workflow.name}
                                </Text>
                            )}
                            <Text size="xs" c="dimmed">
                                {formatDate(workflow.created_at)}
                            </Text>
                        </Box>
                        <Box style={{ flexShrink: 0 }}>
                            <WorkflowStatusBadge status={workflow.status} />
                        </Box>
                    </Group>
                ))}
            </Stack>

            {data.downloads && (
                <>
                    <Divider />

                    <Stack gap="sm">
                        <Group justify="space-between">
                            <Title order={5}>{t("properties.downloads")}</Title>
                            <Text size="sm" c="dimmed">
                                {t("properties.latest", { count: data.downloads.length })}
                            </Text>
                        </Group>
                        {data.downloads.length === 0 ? (
                            <Text size="sm" c="dimmed">
                                {t("properties.noDownloads")}
                            </Text>
                        ) : (
                            data.downloads.map((download) => (
                                <Box key={download.id}>
                                    <Group justify="space-between" align="flex-start" wrap="nowrap">
                                        <Text size="sm" style={{ overflowWrap: "anywhere" }}>
                                            {t(
                                                `properties.${download.action === "opened" ? "opened" : "downloaded"}${download.signed_copy ? "Signed" : ""}`,
                                                {
                                                    name:
                                                        download.user_name ??
                                                        t("properties.removedUser"),
                                                },
                                            )}
                                        </Text>
                                        {download.signed_copy && (
                                            <Badge
                                                variant="light"
                                                color="teal"
                                                tt="none"
                                                style={{ flexShrink: 0 }}
                                            >
                                                {t("properties.signed")}
                                            </Badge>
                                        )}
                                    </Group>
                                    <Text size="xs" c="dimmed">
                                        {formatDate(download.created_at)}
                                        {download.ip_address && (
                                            <Tooltip
                                                label={
                                                    download.user_agent ??
                                                    t("properties.unknownBrowser")
                                                }
                                                multiline
                                                maw={320}
                                                withArrow
                                            >
                                                <span>
                                                    {t("properties.from", {
                                                        ip: download.ip_address,
                                                    })}
                                                </span>
                                            </Tooltip>
                                        )}
                                        {download.impersonator_name &&
                                            t("properties.impersonating", {
                                                name: download.impersonator_name,
                                            })}
                                    </Text>
                                </Box>
                            ))
                        )}
                    </Stack>
                </>
            )}

            <Divider />

            <Stack gap="sm">
                <Title order={5}>{t("properties.folders")}</Title>
                {data.folders.length === 0 ? (
                    <Text size="sm" c="dimmed">
                        {t("properties.noFolders")}
                    </Text>
                ) : (
                    data.folders.map((folder) => (
                        <Group
                            key={folder.id}
                            justify="space-between"
                            align="flex-start"
                            wrap="nowrap"
                        >
                            <Group
                                gap="xs"
                                align="flex-start"
                                wrap="nowrap"
                                style={{ minWidth: 0 }}
                            >
                                <IconFolder
                                    size={16}
                                    stroke={1.5}
                                    color="gray"
                                    style={{ flexShrink: 0, marginTop: 2 }}
                                />
                                <Anchor
                                    component={Link}
                                    href={url.GET("/folders/{folder}", {
                                        params: { path: { folder: folder.id } },
                                    })}
                                    size="sm"
                                    style={{ overflowWrap: "anywhere" }}
                                >
                                    {folder.name}
                                </Anchor>
                            </Group>
                            <Badge
                                variant="light"
                                color="gray"
                                tt="none"
                                maw="40%"
                                style={{ flexShrink: 0 }}
                            >
                                {folder.owned ? t("properties.yours") : folder.owner_name}
                            </Badge>
                        </Group>
                    ))
                )}
            </Stack>
        </Stack>
    );
}
