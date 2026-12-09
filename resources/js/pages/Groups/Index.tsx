import { router, useForm } from "@inertiajs/react";
import {
    Avatar,
    Button,
    Group,
    Modal,
    MultiSelect,
    Paper,
    ScrollArea,
    Stack,
    Table,
    Text,
    Textarea,
    TextInput,
    Tooltip,
} from "@mantine/core";
import { modals } from "@mantine/modals";
import { IconPencil, IconPlus, IconTrash, IconUserCircle } from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["GroupsPageProps"];
type GroupItem = PageProps["groups"][number];
type Member = PageProps["members"][number];

function GroupForm({
    group,
    members,
    onDone,
}: {
    group: GroupItem | null;
    members: Member[];
    onDone: () => void;
}) {
    const form = useForm({
        name: group?.name ?? "",
        description: group?.description ?? "",
        member_ids: group?.members.map((member) => member.id) ?? [],
        sharer_ids: group?.sharers.map((member) => member.id) ?? [],
    });
    const options = members.map((member) => ({
        value: member.id,
        label: `${member.name} (${member.email})`,
    }));

    function submit(event: FormEvent) {
        event.preventDefault();
        const visit = { preserveScroll: true, onSuccess: onDone };

        if (group) form.patch(`/groups/${group.id}`, visit);
        else form.post("/groups", visit);
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label="Name"
                    required
                    data-autofocus
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <Textarea
                    label="Description"
                    autosize
                    minRows={2}
                    value={form.data.description}
                    onChange={(event) => form.setData("description", event.currentTarget.value)}
                    error={form.errors.description}
                />
                <MultiSelect
                    label="Members"
                    description="They can see every folder that's shared with this group."
                    data={options}
                    value={form.data.member_ids}
                    onChange={(value) => form.setData("member_ids", value)}
                    searchable
                    clearable
                    error={form.errors.member_ids}
                />
                <MultiSelect
                    label="Can share folders with this group"
                    description="These people can pick this group when sharing their own folders. They don't have to be members. People who manage groups can always share with any group."
                    data={options}
                    value={form.data.sharer_ids}
                    onChange={(value) => form.setData("sharer_ids", value)}
                    searchable
                    clearable
                    error={form.errors.sharer_ids}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {group ? "Save group" : "Create group"}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function People({ people }: { people: Member[] }) {
    if (people.length === 0) {
        return (
            <Text size="sm" c="dimmed">
                Nobody
            </Text>
        );
    }

    return (
        <Tooltip label={people.map((person) => person.name).join(", ")} multiline maw={320}>
            <Avatar.Group>
                {people.slice(0, 5).map((person) => (
                    <Avatar key={person.id} name={person.name} color="initials" size="sm" />
                ))}
                {people.length > 5 && <Avatar size="sm">+{people.length - 5}</Avatar>}
            </Avatar.Group>
        </Tooltip>
    );
}

function deleteGroup(group: GroupItem) {
    modals.openConfirmModal({
        title: `Delete the ${group.name} group?`,
        children: "Folders shared with it stop being shown to its members.",
        labels: { confirm: "Delete group", cancel: "Cancel" },
        confirmProps: { color: "red" },
        onConfirm: () => router.delete(`/groups/${group.id}`, { preserveScroll: true }),
    });
}

export default function GroupsIndex(props: PageProps) {
    const [editing, setEditing] = useState<GroupItem | "new" | null>(null);

    const sections: ActionSection<GroupItem>[] = [
        {
            actions: [
                {
                    key: "edit",
                    label: "Edit",
                    icon: <IconPencil size={16} />,
                    run: (group) => setEditing(group),
                },
            ],
        },
        {
            actions: [
                {
                    key: "delete",
                    label: "Delete",
                    icon: <IconTrash size={16} />,
                    color: "red",
                    run: deleteGroup,
                },
            ],
        },
    ];

    return (
        <Stack gap="lg">
            <PageHeader
                title={props.title}
                description="Groups of people, such as HR, that folders can be shared with."
                actions={
                    <Button
                        size="sm"
                        leftSection={<IconPlus size={16} />}
                        onClick={() => setEditing("new")}
                    >
                        New group
                    </Button>
                }
            />

            <Paper withBorder radius="sm">
                <ScrollArea>
                    <Table verticalSpacing="sm" horizontalSpacing="md" miw={640}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>Group</Table.Th>
                                <Table.Th>Members</Table.Th>
                                <Table.Th>Can share folders with it</Table.Th>
                                <Table.Th />
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {props.groups.map((group) => (
                                <Table.Tr key={group.id}>
                                    <Table.Td>
                                        <Text size="sm" fw={500}>
                                            {group.name}
                                        </Text>
                                        {group.description && (
                                            <Text size="xs" c="dimmed" lineClamp={2}>
                                                {group.description}
                                            </Text>
                                        )}
                                    </Table.Td>
                                    <Table.Td>
                                        <People people={group.members} />
                                    </Table.Td>
                                    <Table.Td>
                                        <People people={group.sharers} />
                                    </Table.Td>
                                    <Table.Td>
                                        <Group justify="flex-end">
                                            <ActionMenu item={group} sections={sections} />
                                        </Group>
                                    </Table.Td>
                                </Table.Tr>
                            ))}
                        </Table.Tbody>
                    </Table>
                </ScrollArea>
                {props.groups.length === 0 && (
                    <Stack align="center" py="xl" gap="xs">
                        <IconUserCircle size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed">
                            No groups yet.
                        </Text>
                    </Stack>
                )}
            </Paper>

            <Modal
                opened={editing !== null}
                onClose={() => setEditing(null)}
                title={editing === "new" ? "New group" : `Edit ${editing?.name ?? "group"}`}
                size="lg"
            >
                {editing !== null && (
                    <GroupForm
                        key={editing === "new" ? "new" : editing.id}
                        group={editing === "new" ? null : editing}
                        members={props.members}
                        onDone={() => setEditing(null)}
                    />
                )}
            </Modal>
        </Stack>
    );
}
