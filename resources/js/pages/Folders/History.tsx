import { Link, router } from "@inertiajs/react";
import {
    Anchor,
    Breadcrumbs,
    Group,
    Pagination,
    Paper,
    ScrollArea,
    Stack,
    Table,
    Text,
} from "@mantine/core";
import { IconHistory } from "@tabler/icons-react";
import { useTranslation } from "react-i18next";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["FolderHistoryPageProps"];

export default function FolderHistory(props: PageProps) {
    const { t } = useTranslation("folders");

    const { folder } = props;

    return (
        <Stack gap="lg">
            <Breadcrumbs>
                <Anchor component={Link} href={url.GET("/folders")} size="sm">
                    {t("history.folders")}
                </Anchor>
                {folder.deleted ? (
                    <Text size="sm">{folder.name}</Text>
                ) : (
                    <Anchor
                        component={Link}
                        href={url.GET("/folders/{folder}", {
                            params: { path: { folder: folder.id } },
                        })}
                        size="sm"
                    >
                        {folder.name}
                    </Anchor>
                )}
                <Text size="sm" fw={500}>
                    {t("history.history")}
                </Text>
            </Breadcrumbs>

            <PageHeader
                title={t("history.title", { folder: folder.name })}
                description={
                    folder.deleted ? t("history.everyChangeToThe") : t("history.everyChangeToThe2")
                }
            />

            {props.entries.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconHistory size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed" ta="center">
                            {t("history.nothingHasBeenRecorded")}
                        </Text>
                    </Stack>
                </Paper>
            ) : (
                <Paper withBorder radius="sm">
                    <ScrollArea>
                        <Table verticalSpacing="sm" horizontalSpacing="md" miw={560}>
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>{t("history.when")}</Table.Th>
                                    <Table.Th>{t("history.what")}</Table.Th>
                                    <Table.Th>{t("history.by")}</Table.Th>
                                </Table.Tr>
                            </Table.Thead>
                            <Table.Tbody>
                                {props.entries.map((entry) => (
                                    <Table.Tr key={entry.id}>
                                        <Table.Td style={{ whiteSpace: "nowrap" }}>
                                            <Text size="sm">{formatDate(entry.created_at)}</Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm" fw={500}>
                                                {entry.summary}
                                            </Text>
                                            {entry.details.map((line) => (
                                                <Text key={line} size="xs" c="dimmed">
                                                    {line}
                                                </Text>
                                            ))}
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm">{entry.actor_name ?? "Paperless"}</Text>
                                            {entry.impersonator_name && (
                                                <Text size="xs" c="orange">
                                                    {t("history.impersonatedBy", {
                                                        impersonatorName: entry.impersonator_name,
                                                    })}
                                                </Text>
                                            )}
                                        </Table.Td>
                                    </Table.Tr>
                                ))}
                            </Table.Tbody>
                        </Table>
                    </ScrollArea>
                </Paper>
            )}

            <Group justify="flex-end">
                <Pagination
                    size="sm"
                    value={props.current_page}
                    total={props.last_page}
                    disabled={props.last_page <= 1}
                    onChange={(page) =>
                        router.get(window.location.pathname, page > 1 ? { page } : {}, {
                            preserveScroll: true,
                        })
                    }
                />
            </Group>
        </Stack>
    );
}
