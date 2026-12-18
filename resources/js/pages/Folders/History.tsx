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
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["FolderHistoryPageProps"];

export default function FolderHistory(props: PageProps) {
    const { folder } = props;

    return (
        <Stack gap="lg">
            <Breadcrumbs>
                <Anchor component={Link} href="/folders" size="sm">
                    Folders
                </Anchor>
                {folder.deleted ? (
                    <Text size="sm">{folder.name}</Text>
                ) : (
                    <Anchor component={Link} href={`/folders/${folder.id}`} size="sm">
                        {folder.name}
                    </Anchor>
                )}
                <Text size="sm" fw={500}>
                    History
                </Text>
            </Breadcrumbs>

            <PageHeader
                title={props.title}
                description={
                    folder.deleted
                        ? "Every change to the folder, newest first. It has been deleted."
                        : "Every change to the folder, newest first: renaming, sharing, its owner, and documents added and taken out."
                }
            />

            {props.entries.length === 0 ? (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconHistory size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed" ta="center">
                            Nothing has been recorded for this folder yet.
                        </Text>
                    </Stack>
                </Paper>
            ) : (
                <Paper withBorder radius="sm">
                    <ScrollArea>
                        <Table verticalSpacing="sm" horizontalSpacing="md" miw={560}>
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>When</Table.Th>
                                    <Table.Th>What</Table.Th>
                                    <Table.Th>By</Table.Th>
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
