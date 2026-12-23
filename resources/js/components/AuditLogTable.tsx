import { Paper, ScrollArea, Table, Text } from "@mantine/core";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type Entry = components["schemas"]["FolderLogEntry"];

/**
 * Recorded changes, newest first: when, what changed and who did it (and who was impersonating
 * them). `extraColumn` adds a last column, such as the organization a change was made in.
 */
export default function AuditLogTable<T extends Entry>({
    entries,
    miw,
    extraColumn,
}: {
    entries: T[];
    miw?: number;
    extraColumn?: { label: string; render: (entry: T) => ReactNode };
}) {
    const { t } = useTranslation("common");

    return (
        <Paper withBorder radius="sm">
            <ScrollArea>
                <Table verticalSpacing="sm" horizontalSpacing="md" miw={miw}>
                    <Table.Thead>
                        <Table.Tr>
                            <Table.Th>{t("auditLog.when")}</Table.Th>
                            <Table.Th>{t("auditLog.what")}</Table.Th>
                            <Table.Th>{t("auditLog.by")}</Table.Th>
                            {extraColumn && <Table.Th>{extraColumn.label}</Table.Th>}
                        </Table.Tr>
                    </Table.Thead>
                    <Table.Tbody>
                        {entries.map((entry) => (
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
                                            {t("auditLog.impersonatedBy", {
                                                impersonatorName: entry.impersonator_name,
                                            })}
                                        </Text>
                                    )}
                                </Table.Td>
                                {extraColumn && <Table.Td>{extraColumn.render(entry)}</Table.Td>}
                            </Table.Tr>
                        ))}
                    </Table.Tbody>
                </Table>
            </ScrollArea>
        </Paper>
    );
}
