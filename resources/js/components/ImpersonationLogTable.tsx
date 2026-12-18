import { Badge, Code, Group, Paper, ScrollArea, Stack, Table, Text, Tooltip } from "@mantine/core";
import { IconUserShare } from "@tabler/icons-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import OwnerCell from "@/components/OwnerCell";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type Log = components["schemas"]["ImpersonationLogItem"];

function statusColor(status: number) {
    if (status >= 500) return "red";
    if (status >= 400) return "orange";
    if (status >= 300) return "blue";
    return "green";
}

function Request({ log }: { log: Log }) {
    const url = log.query_string ? `${log.path}?${log.query_string}` : log.path;

    return (
        <Stack gap={2} style={{ minWidth: 0 }}>
            <Group gap={6} wrap="nowrap">
                <Badge size="sm" variant="default" ff="monospace" style={{ flexShrink: 0 }}>
                    {log.method}
                </Badge>
                <Tooltip label={url} openDelay={400} multiline maw={480}>
                    <Text size="sm" ff="monospace" lineClamp={1} style={{ wordBreak: "break-all" }}>
                        {url}
                    </Text>
                </Tooltip>
            </Group>
            {log.route && log.route !== log.path && (
                <Text size="xs" c="dimmed" ff="monospace" lineClamp={1}>
                    {log.route}
                </Text>
            )}
        </Stack>
    );
}

function Client({ log }: { log: Log }) {
    const { t } = useTranslation("organization");

    return (
        <Tooltip
            label={log.user_agent ?? t("impersonationLogTable.noUserAgent")}
            openDelay={400}
            multiline
            maw={400}
        >
            <Code>{log.ip_address ?? "—"}</Code>
        </Tooltip>
    );
}

/**
 * Requests made while impersonating: who acted as whom, what they asked for and how it went.
 * `extraColumn` adds a column after the time, such as the organization on the platform.
 */
export default function ImpersonationLogTable<T extends Log>({
    logs,
    extraColumn,
}: {
    logs: T[];
    extraColumn?: { label: string; render: (log: T) => ReactNode };
}) {
    const { t } = useTranslation("organization");

    return (
        <Paper withBorder radius="sm">
            <ScrollArea>
                <Table verticalSpacing="sm" horizontalSpacing="md" miw={1000} highlightOnHover>
                    <Table.Thead>
                        <Table.Tr>
                            <Table.Th>{t("impersonationLogTable.when")}</Table.Th>
                            {extraColumn && <Table.Th>{extraColumn.label}</Table.Th>}
                            <Table.Th>{t("impersonationLogTable.impersonator")}</Table.Th>
                            <Table.Th w={24} />
                            <Table.Th>{t("impersonationLogTable.actingAs")}</Table.Th>
                            <Table.Th>{t("impersonationLogTable.request")}</Table.Th>
                            <Table.Th>{t("impersonationLogTable.status")}</Table.Th>
                            <Table.Th>{t("impersonationLogTable.ip")}</Table.Th>
                        </Table.Tr>
                    </Table.Thead>
                    <Table.Tbody>
                        {logs.map((log) => (
                            <Table.Tr key={log.id}>
                                <Table.Td>
                                    <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                        {formatDate(log.created_at)}
                                    </Text>
                                </Table.Td>
                                {extraColumn && <Table.Td>{extraColumn.render(log)}</Table.Td>}
                                <Table.Td>
                                    <OwnerCell owner={log.impersonator} />
                                </Table.Td>
                                <Table.Td>
                                    <IconUserShare
                                        size={16}
                                        color="gray"
                                        aria-label={t("impersonationLogTable.as")}
                                    />
                                </Table.Td>
                                <Table.Td>
                                    <OwnerCell owner={log.user} />
                                </Table.Td>
                                <Table.Td maw={360}>
                                    <Request log={log} />
                                </Table.Td>
                                <Table.Td>
                                    <Badge
                                        size="sm"
                                        variant="light"
                                        color={statusColor(log.status)}
                                    >
                                        {log.status}
                                    </Badge>
                                </Table.Td>
                                <Table.Td>
                                    <Client log={log} />
                                </Table.Td>
                            </Table.Tr>
                        ))}
                    </Table.Tbody>
                </Table>
            </ScrollArea>
        </Paper>
    );
}
