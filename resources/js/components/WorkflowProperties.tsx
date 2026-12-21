import { Link } from "@inertiajs/react";
import { Anchor, Box, Divider, Group, Loader, SimpleGrid, Stack, Text, Title } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import ApprovalTimeline from "@/components/ApprovalTimeline";
import DocumentId from "@/components/DocumentId";
import { WorkflowStatusBadge, WorkflowTypeBadge } from "@/components/WorkflowBadges";
import { api } from "@/lib/api";
import { openDocument } from "@/lib/documents";
import { formatDate } from "@/lib/format";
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

/** A workflow at a glance: its document, dates, levels and signatories, and activity counts. */
export default function WorkflowProperties({ workflowId }: { workflowId: string }) {
    const { t } = useTranslation("workflows");

    const { data, error, isPending } = useQuery({
        queryKey: ["workflow-properties", workflowId],
        queryFn: async ({ signal }) => {
            const { data, error } = await api.GET("/workflows/{document_workflow}/properties", {
                params: { path: { document_workflow: workflowId } },
                signal,
            });

            if (error || !data) throw new Error(t("workflowProperties.theWorkflowSProperties"));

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
                {error?.message ?? t("workflowProperties.theWorkflowSProperties")}
            </Text>
        );
    }

    const signatoryCount = data.levels.reduce((sum, level) => sum + level.approvers.length, 0);

    return (
        <Stack gap="lg">
            <Stack gap="sm">
                <Stack gap={4}>
                    <Anchor
                        component={Link}
                        href={url.GET("/workflows/{document_workflow}/approvals", {
                            params: { path: { document_workflow: data.id } },
                        })}
                        fw={600}
                        c="inherit"
                    >
                        {data.name}
                    </Anchor>
                    <Group gap="xs">
                        <WorkflowStatusBadge status={data.status} />
                        <WorkflowTypeBadge type={data.type} always />
                    </Group>
                </Stack>

                <Property label={t("workflowProperties.document")}>
                    {data.document.can_download ? (
                        <Anchor
                            component="button"
                            size="sm"
                            onClick={() => openDocument(data.document.id)}
                            style={{ wordBreak: "break-all", textAlign: "left" }}
                        >
                            {data.document.original_filename}
                        </Anchor>
                    ) : (
                        <Text size="sm" style={{ wordBreak: "break-all" }}>
                            {data.document.original_filename}
                        </Text>
                    )}
                    <DocumentId id={data.document.id} />
                </Property>

                <SimpleGrid cols={2} spacing="sm">
                    <Property label={t("workflowProperties.createdBy")}>
                        {data.created_by_name}
                    </Property>
                    <Property label={t("workflowProperties.created")}>
                        {formatDate(data.created_at)}
                    </Property>
                    <Property label={t("workflowProperties.started")}>
                        {formatDate(data.started_at)}
                    </Property>
                    <Property
                        label={
                            data.recalled_at
                                ? t("workflowProperties.recalled")
                                : t("workflowProperties.finished")
                        }
                    >
                        {formatDate(data.recalled_at ?? data.completed_at)}
                    </Property>
                    <Property label={t("workflowProperties.signedCopy")}>
                        {data.signed
                            ? t("workflowProperties.made")
                            : t("workflowProperties.notYet")}
                    </Property>
                </SimpleGrid>
            </Stack>

            <Divider />

            <SimpleGrid cols={3} spacing="sm">
                <Property label={t("workflowProperties.signatories")}>{signatoryCount}</Property>
                <Property label={t("workflowProperties.signatureBoxes")}>{data.box_count}</Property>
                <Property label={t("workflowProperties.comments")}>{data.comment_count}</Property>
                <Property label={t("workflowProperties.levels")}>{data.levels.length}</Property>
                <Property label={t("workflowProperties.recallRequests")}>
                    {data.recall_count}
                </Property>
            </SimpleGrid>

            <Divider />

            <Stack gap="sm">
                <Title order={5}>{t("workflowProperties.levels")}</Title>
                <ApprovalTimeline levels={data.levels} compact />
            </Stack>
        </Stack>
    );
}
