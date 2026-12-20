import { Link } from "@inertiajs/react";
import { Alert, Anchor, Group, Paper, Stack, Table, Text } from "@mantine/core";
import { IconCircleCheck, IconCircleX } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import PageHeader from "@/components/PageHeader";
import PdfVerifier, { SealDetails } from "@/components/PdfVerifier";
import { WorkflowStatusBadge } from "@/components/WorkflowBadges";
import { api } from "@/lib/api";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type Answer = components["schemas"]["VerificationResponse"];

async function check(sha256: string): Promise<Answer> {
    const { data, error } = await api.GET("/verifications/{sha256}", {
        params: { path: { sha256 } },
    });
    if (error || !data) throw new Error(error?.message);
    return data;
}

/** A member checks a PDF, and sees which of their organization's workflows it belongs to. */
export default function VerificationsIndex() {
    const { t } = useTranslation(["documents", "public"]);

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("verifications.title")}
                description={t("verifications.description")}
            />

            <Paper withBorder radius="md" p="xl" w="100%" maw={880} mx="auto">
                <PdfVerifier check={check}>
                    {(answer, seal) => (
                        <Stack gap="sm">
                            {answer.signed_copy ? (
                                <Alert
                                    color="green"
                                    variant="light"
                                    icon={<IconCircleCheck size={18} />}
                                >
                                    {t("verifications.isASignedCopy", {
                                        approvedAt: formatDate(answer.signed_copy.approved_at),
                                    })}
                                </Alert>
                            ) : answer.workflows.length === 0 ? (
                                <Alert
                                    color="yellow"
                                    variant="light"
                                    icon={<IconCircleX size={18} />}
                                >
                                    {seal === "changed"
                                        ? t("public:pdfVerifier.sealChanged")
                                        : seal === "intact"
                                          ? t("public:pdfVerifier.sealUnknown")
                                          : t("verifications.noMatch")}
                                </Alert>
                            ) : null}

                            {answer.signed_copy?.seal && (
                                <SealDetails seal={answer.signed_copy.seal} />
                            )}

                            {answer.workflows.length > 0 && (
                                <Table verticalSpacing="xs">
                                    <Table.Thead>
                                        <Table.Tr>
                                            <Table.Th>{t("verifications.workflow")}</Table.Th>
                                            <Table.Th>{t("verifications.file")}</Table.Th>
                                            <Table.Th>{t("verifications.status")}</Table.Th>
                                            <Table.Th>{t("verifications.approved")}</Table.Th>
                                        </Table.Tr>
                                    </Table.Thead>
                                    <Table.Tbody>
                                        {answer.workflows.map((workflow) => (
                                            <Table.Tr key={`${workflow.id}-${workflow.matched}`}>
                                                <Table.Td>
                                                    <Stack gap={0}>
                                                        <Anchor
                                                            component={Link}
                                                            href={url.GET(
                                                                "/workflows/{document_workflow}/approvals",
                                                                {
                                                                    params: {
                                                                        path: {
                                                                            document_workflow:
                                                                                workflow.id,
                                                                        },
                                                                    },
                                                                },
                                                            )}
                                                            size="sm"
                                                        >
                                                            {workflow.name}
                                                        </Anchor>
                                                        <Text size="xs" c="dimmed">
                                                            {workflow.document_name}
                                                        </Text>
                                                    </Stack>
                                                </Table.Td>
                                                <Table.Td>
                                                    <Text size="sm">
                                                        {workflow.matched === "signed_copy"
                                                            ? t("verifications.itsSignedCopy")
                                                            : t("verifications.itsOriginal")}
                                                    </Text>
                                                </Table.Td>
                                                <Table.Td>
                                                    <Group gap={4}>
                                                        <WorkflowStatusBadge
                                                            status={workflow.status}
                                                        />
                                                    </Group>
                                                </Table.Td>
                                                <Table.Td>
                                                    <Text size="sm">
                                                        {formatDate(workflow.approved_at)}
                                                    </Text>
                                                </Table.Td>
                                            </Table.Tr>
                                        ))}
                                    </Table.Tbody>
                                </Table>
                            )}
                        </Stack>
                    )}
                </PdfVerifier>
            </Paper>
        </Stack>
    );
}
