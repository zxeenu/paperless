import { router, useForm } from "@inertiajs/react";
import {
    Badge,
    Button,
    Group,
    Modal,
    Pagination,
    Paper,
    ScrollArea,
    Select,
    Stack,
    Switch,
    Table,
    Text,
    TextInput,
} from "@mantine/core";
import { useDebouncedCallback } from "@mantine/hooks";
import {
    IconFolder,
    IconHistory,
    IconListCheck,
    IconLock,
    IconSearch,
    IconUserShare,
    IconWorld,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import OwnerCell from "@/components/OwnerCell";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["OrganizationFoldersPageProps"];
type Folder = PageProps["folders"][number];
type Member = PageProps["members"][number];

function ChangeOwnerForm({
    folder,
    members,
    onDone,
}: {
    folder: Folder;
    members: Member[];
    onDone: () => void;
}) {
    const form = useForm({ user_id: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(`/folders/${folder.id}/owner`, { preserveScroll: true, onSuccess: onDone });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Text size="sm">
                    The new owner can rename, share and delete it. {folder.owner.name} loses it,
                    keeping only what other shares show them. This is recorded in the folder's
                    history.
                </Text>
                <Select
                    label="New owner"
                    placeholder="Choose a member"
                    data={members
                        .filter((member) => member.id !== folder.owner.id)
                        .map((member) => ({
                            value: member.id,
                            label: `${member.name} (${member.email})`,
                        }))}
                    value={form.data.user_id || null}
                    onChange={(value) => form.setData("user_id", value ?? "")}
                    searchable
                    data-autofocus
                    error={form.errors.user_id}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing} disabled={!form.data.user_id}>
                        Change owner
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function Sharing({ folder }: { folder: Folder }) {
    return (
        <Group gap={4}>
            {folder.visibility === "organization" ? (
                <Badge variant="light" leftSection={<IconWorld size={12} />} tt="none">
                    Everyone
                </Badge>
            ) : (
                <Badge variant="light" color="gray" leftSection={<IconLock size={12} />} tt="none">
                    Chosen people
                </Badge>
            )}
            {folder.show_workflows && (
                <Badge
                    variant="light"
                    color="teal"
                    leftSection={<IconListCheck size={12} />}
                    tt="none"
                >
                    Shows workflows
                </Badge>
            )}
        </Group>
    );
}

export default function OrganizationFolders(props: PageProps) {
    const { filters } = props;
    const [search, setSearch] = useState(filters.search);
    const [changing, setChanging] = useState<Folder | null>(null);

    const actions: ActionSection<Folder>[] = [
        {
            actions: [
                {
                    key: "owner",
                    label: "Change owner",
                    icon: <IconUserShare size={16} />,
                    run: (folder) => setChanging(folder),
                },
                {
                    key: "history",
                    label: "History",
                    icon: <IconHistory size={16} />,
                    run: (folder) => router.visit(`/folders/${folder.id}/history`),
                },
            ],
        },
    ];

    function applyFilters(next: { search?: string; orphaned?: boolean; page?: number }) {
        const term = (next.search ?? search).trim();
        const orphaned = next.orphaned ?? filters.orphaned;

        router.get(
            "/organization/folders",
            {
                ...(term ? { search: term } : {}),
                ...(orphaned ? { orphaned: true } : {}),
                ...(next.page && next.page > 1 ? { page: next.page } : {}),
            },
            { preserveState: true, preserveScroll: true, replace: true },
        );
    }

    const searchLater = useDebouncedCallback((term: string) => applyFilters({ search: term }), 300);
    const filtered = Boolean(filters.search || filters.orphaned);

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Every folder in the organization and who owns it. Give a folder a new owner when its owner leaves or moves on."
            />

            <Group justify="space-between" gap="sm">
                <Switch
                    label="Only folders whose owner has left"
                    checked={filters.orphaned}
                    onChange={(event) => applyFilters({ orphaned: event.currentTarget.checked })}
                />
                <TextInput
                    placeholder="Search by name"
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => {
                        setSearch(event.currentTarget.value);
                        searchLater(event.currentTarget.value);
                    }}
                    w={{ base: "100%", sm: 260 }}
                    aria-label="Search folders"
                />
            </Group>

            <Paper withBorder radius="sm">
                {props.folders.length === 0 ? (
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconFolder size={32} stroke={1.5} color="gray" />
                        <Text size="sm" fw={500}>
                            {filtered ? "No folders match" : "No folders yet"}
                        </Text>
                    </Stack>
                ) : (
                    <ScrollArea>
                        <Table verticalSpacing="sm" horizontalSpacing="md" miw={760}>
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>Folder</Table.Th>
                                    <Table.Th>Owner</Table.Th>
                                    <Table.Th>Shared with</Table.Th>
                                    <Table.Th>Documents</Table.Th>
                                    <Table.Th>Created</Table.Th>
                                    <Table.Th w={60} />
                                </Table.Tr>
                            </Table.Thead>
                            <Table.Tbody>
                                {props.folders.map((folder) => (
                                    <Table.Tr key={folder.id}>
                                        <Table.Td>
                                            <Group gap="sm" wrap="nowrap">
                                                <IconFolder size={20} stroke={1.5} color="gray" />
                                                <Text size="sm" fw={500} lineClamp={1}>
                                                    {folder.name}
                                                </Text>
                                            </Group>
                                        </Table.Td>
                                        <Table.Td>
                                            <Stack gap={4} align="flex-start">
                                                <OwnerCell owner={folder.owner} />
                                                {!folder.owner_is_member && (
                                                    <Badge color="orange" variant="light" tt="none">
                                                        Left the organization
                                                    </Badge>
                                                )}
                                            </Stack>
                                        </Table.Td>
                                        <Table.Td>
                                            <Sharing folder={folder} />
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm">{folder.document_count}</Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                                {formatDate(folder.created_at)}
                                            </Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <Group justify="flex-end">
                                                <ActionMenu
                                                    item={folder}
                                                    sections={actions}
                                                    label="Folder actions"
                                                />
                                            </Group>
                                        </Table.Td>
                                    </Table.Tr>
                                ))}
                            </Table.Tbody>
                        </Table>
                    </ScrollArea>
                )}
            </Paper>

            <Group justify="space-between" align="center">
                <Text size="xs" c="dimmed">
                    {props.total} folder{props.total === 1 ? "" : "s"}
                </Text>
                <Pagination
                    size="sm"
                    value={props.current_page}
                    total={props.last_page}
                    onChange={(page) => applyFilters({ page })}
                    disabled={props.last_page <= 1}
                />
            </Group>

            <Modal
                opened={changing !== null}
                onClose={() => setChanging(null)}
                title={changing ? `Change the owner of ${changing.name}` : undefined}
            >
                {changing && (
                    <ChangeOwnerForm
                        folder={changing}
                        members={props.members}
                        onDone={() => setChanging(null)}
                    />
                )}
            </Modal>
        </Stack>
    );
}
