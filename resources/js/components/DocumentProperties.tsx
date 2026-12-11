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
import { WorkflowStatusBadge } from "@/components/WorkflowBadges";
import WorkflowSummary from "@/components/WorkflowSummary";
import { api } from "@/lib/api";
import { formatBytes, formatDate } from "@/lib/format";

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
    const { data, error, isPending } = useQuery({
        queryKey: ["document-properties", documentId],
        queryFn: async ({ signal }) => {
            const { data, error } = await api.GET("/documents/{document}/properties", {
                params: { path: { document: documentId } },
                signal,
            });

            if (error || !data) throw new Error("The document's properties could not be loaded.");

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
                {error?.message ?? "The document's properties could not be loaded."}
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
                    <Property label="Uploaded by">{data.uploader_name ?? "—"}</Property>
                    <Property label="Uploaded">{formatDate(data.upload_started)}</Property>
                    <Property label="Size">{formatBytes(data.size_bytes)}</Property>
                    <Property label="Type">{data.content_type}</Property>
                </SimpleGrid>
                {data.sha256 && (
                    <Property label="SHA-256">
                        <Code style={{ wordBreak: "break-all" }}>{data.sha256}</Code>
                    </Property>
                )}
            </Stack>

            <Divider />

            <Stack gap="sm">
                <Group justify="space-between">
                    <Title order={5}>Workflows</Title>
                    <Text size="sm" c="dimmed">
                        {data.workflows.length} in total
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
                                    href={`/workflows/${workflow.id}/approvals`}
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
                            <Title order={5}>Downloads</Title>
                            <Text size="sm" c="dimmed">
                                Latest {data.downloads.length}
                            </Text>
                        </Group>
                        {data.downloads.length === 0 ? (
                            <Text size="sm" c="dimmed">
                                Nobody has opened or downloaded it yet.
                            </Text>
                        ) : (
                            data.downloads.map((download) => (
                                <Box key={download.id}>
                                    <Group justify="space-between" align="flex-start" wrap="nowrap">
                                        <Text size="sm" style={{ overflowWrap: "anywhere" }}>
                                            {download.user_name ?? "Someone since removed"}{" "}
                                            {download.action}{" "}
                                            {download.signed_copy ? "the signed copy" : "it"}
                                        </Text>
                                        {download.signed_copy && (
                                            <Badge
                                                variant="light"
                                                color="teal"
                                                tt="none"
                                                style={{ flexShrink: 0 }}
                                            >
                                                Signed
                                            </Badge>
                                        )}
                                    </Group>
                                    <Text size="xs" c="dimmed">
                                        {formatDate(download.created_at)}
                                        {download.ip_address && (
                                            <Tooltip
                                                label={download.user_agent ?? "Unknown browser"}
                                                multiline
                                                maw={320}
                                                withArrow
                                            >
                                                <span> · from {download.ip_address}</span>
                                            </Tooltip>
                                        )}
                                        {download.impersonator_name &&
                                            ` · by ${download.impersonator_name}, impersonating`}
                                    </Text>
                                </Box>
                            ))
                        )}
                    </Stack>
                </>
            )}

            <Divider />

            <Stack gap="sm">
                <Title order={5}>Folders</Title>
                {data.folders.length === 0 ? (
                    <Text size="sm" c="dimmed">
                        Not in any folder you can see.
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
                                    href={`/folders/${folder.id}`}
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
                                {folder.owned ? "Yours" : folder.owner_name}
                            </Badge>
                        </Group>
                    ))
                )}
            </Stack>
        </Stack>
    );
}
