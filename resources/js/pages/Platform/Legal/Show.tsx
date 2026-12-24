import { router } from "@inertiajs/react";
import { Paper, ScrollArea, Stack, Table, Tabs, Text, Title } from "@mantine/core";
import { useTranslation } from "react-i18next";
import ListFooter from "@/components/ListFooter";
import Markdown from "@/components/Markdown";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformLegalDocumentPageProps"];

/** One version as published, and everyone who agreed to it, with when and from where. */
export default function PlatformLegalShow(props: PageProps) {
    const { t } = useTranslation("platform");
    const { document, acceptances } = props;

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description={t("legal.writtenIn", { file: document.file, sha256: document.sha256 })}
            />

            {document.changes_en && (
                <Paper withBorder radius="sm" p="md">
                    <Text size="sm" fw={600} mb={4}>
                        {t("legal.whatChanged")}
                    </Text>
                    <Text size="sm" style={{ whiteSpace: "pre-line" }}>
                        {document.changes_en}
                    </Text>
                    {document.changes_dv && (
                        <Text size="sm" dir="rtl" mt="xs" style={{ whiteSpace: "pre-line" }}>
                            {document.changes_dv}
                        </Text>
                    )}
                </Paper>
            )}

            <Paper withBorder radius="sm" p="md">
                <Tabs defaultValue="en">
                    <Tabs.List>
                        <Tabs.Tab value="en">{t("legal.english")}</Tabs.Tab>
                        {document.body_dv && <Tabs.Tab value="dv">{t("legal.dhivehi")}</Tabs.Tab>}
                    </Tabs.List>
                    <Tabs.Panel value="en" pt="md">
                        <ScrollArea.Autosize mah={480}>
                            <Markdown>{document.body_en}</Markdown>
                        </ScrollArea.Autosize>
                    </Tabs.Panel>
                    {document.body_dv && (
                        <Tabs.Panel value="dv" pt="md">
                            <ScrollArea.Autosize mah={480}>
                                <Markdown dir="rtl">{document.body_dv}</Markdown>
                            </ScrollArea.Autosize>
                        </Tabs.Panel>
                    )}
                </Tabs>
            </Paper>

            <Title order={3}>{t("legal.whoAgreed")}</Title>
            <Paper withBorder radius="sm">
                <ScrollArea>
                    <Table verticalSpacing="sm" miw={760}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>{t("legal.person")}</Table.Th>
                                <Table.Th>{t("legal.organization")}</Table.Th>
                                <Table.Th>{t("legal.agreedAt")}</Table.Th>
                                <Table.Th>{t("legal.from")}</Table.Th>
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {acceptances.length === 0 && (
                                <Table.Tr>
                                    <Table.Td colSpan={4}>
                                        <Text size="sm" c="dimmed" ta="center" py="md">
                                            {t("legal.nobodyYet")}
                                        </Text>
                                    </Table.Td>
                                </Table.Tr>
                            )}
                            {acceptances.map((acceptance) => (
                                <Table.Tr key={acceptance.id}>
                                    <Table.Td>
                                        <Text size="sm" fw={500}>
                                            {acceptance.name}
                                        </Text>
                                        <Text size="xs" c="dimmed">
                                            {acceptance.email}
                                        </Text>
                                    </Table.Td>
                                    <Table.Td>
                                        <Text size="sm">{acceptance.tenant?.name ?? "—"}</Text>
                                    </Table.Td>
                                    <Table.Td>{formatDate(acceptance.accepted_at)}</Table.Td>
                                    <Table.Td>
                                        <Text size="sm">{acceptance.ip_address ?? "—"}</Text>
                                        <Text size="xs" c="dimmed" lineClamp={1} maw={260}>
                                            {acceptance.user_agent}
                                        </Text>
                                    </Table.Td>
                                </Table.Tr>
                            ))}
                        </Table.Tbody>
                    </Table>
                </ScrollArea>
            </Paper>

            <ListFooter
                label={t("legal.agreements", { count: props.total })}
                page={props.current_page}
                lastPage={props.last_page}
                onChange={(page) => router.get(document.href, { page }, { preserveScroll: true })}
            />
        </Stack>
    );
}
