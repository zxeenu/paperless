import { Link } from "@inertiajs/react";
import { Anchor, Badge, Code, Paper, ScrollArea, Stack, Table, Text } from "@mantine/core";
import { useTranslation } from "react-i18next";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformLegalDocumentsPageProps"];

/** Every version in `resources/legal/`, and how many have agreed to each. */
export default function PlatformLegalIndex({ documents }: PageProps) {
    const { t } = useTranslation("platform");

    return (
        <Stack gap="lg">
            <PageHeader title={t("legal.title")} description={t("legal.description")} />
            <Text size="sm" c="dimmed">
                {t("legal.toPublish")} {/* i18n-ignore: a path in the repository */}
                <Code>resources/legal/terms/2027-01-01.en.md</Code>
            </Text>

            <Paper withBorder radius="sm">
                <ScrollArea>
                    <Table verticalSpacing="sm" miw={640}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>{t("legal.document")}</Table.Th>
                                <Table.Th>{t("legal.takesEffect")}</Table.Th>
                                <Table.Th>{t("legal.status")}</Table.Th>
                                <Table.Th>{t("legal.dhivehi")}</Table.Th>
                                <Table.Th ta="end">{t("legal.agreed")}</Table.Th>
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {documents.length === 0 && (
                                <Table.Tr>
                                    <Table.Td colSpan={5}>
                                        <Text size="sm" c="dimmed" ta="center" py="md">
                                            {t("legal.nothingPublished")}
                                        </Text>
                                    </Table.Td>
                                </Table.Tr>
                            )}
                            {documents.map((document) => (
                                <Table.Tr key={document.href}>
                                    <Table.Td>
                                        <Anchor
                                            component={Link}
                                            size="sm"
                                            fw={500}
                                            href={document.href}
                                        >
                                            {document.title}
                                        </Anchor>
                                    </Table.Td>
                                    <Table.Td>{document.version}</Table.Td>
                                    <Table.Td>
                                        {document.in_force ? (
                                            <Badge color="forest" variant="light">
                                                {t("legal.inForce")}
                                            </Badge>
                                        ) : document.upcoming ? (
                                            <Badge color="blue" variant="light">
                                                {t("legal.upcoming")}
                                            </Badge>
                                        ) : (
                                            <Badge color="gray" variant="light">
                                                {t("legal.superseded")}
                                            </Badge>
                                        )}
                                    </Table.Td>
                                    <Table.Td>
                                        {document.has_translation ? t("legal.yes") : t("legal.no")}
                                    </Table.Td>
                                    <Table.Td ta="end">{document.acceptances}</Table.Td>
                                </Table.Tr>
                            ))}
                        </Table.Tbody>
                    </Table>
                </ScrollArea>
            </Paper>
        </Stack>
    );
}
