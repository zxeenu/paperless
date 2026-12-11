import { router } from "@inertiajs/react";
import { Group, Pagination, Paper, ScrollArea, Stack, Table, Text } from "@mantine/core";
import { IconHistory } from "@tabler/icons-react";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["UserLogPageProps"];

/** Every recorded change to someone's account, newest first, as a log page shows it. */
export default function UserLog({ props, description }: { props: PageProps; description: string }) {
    return (
        <Stack gap="lg">
            <PageHeader title={props.title} description={description} />

            {props.entries.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconHistory size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed" ta="center">
                            Nothing has been recorded for {props.user.name} yet.
                        </Text>
                    </Stack>
                </Paper>
            ) : (
                <Paper withBorder radius="sm">
                    <ScrollArea>
                        <Table verticalSpacing="sm" horizontalSpacing="md">
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>When</Table.Th>
                                    <Table.Th>What</Table.Th>
                                    <Table.Th>By</Table.Th>
                                    <Table.Th>Where</Table.Th>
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
                                                    impersonated by {entry.impersonator_name}
                                                </Text>
                                            )}
                                        </Table.Td>
                                        <Table.Td>
                                            <Text
                                                size="sm"
                                                c={entry.organization ? undefined : "dimmed"}
                                            >
                                                {entry.organization ?? "Their account"}
                                            </Text>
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
