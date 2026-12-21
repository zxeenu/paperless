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
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection, rowProps } from "@/components/ActionMenu";
import PageHeader from "@/components/PageHeader";
import i18n from "@/i18n";
import { url } from "@/lib/url";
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
    const { t } = useTranslation("groups");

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

        if (group)
            form.patch(
                url.PATCH("/groups/{group}", { params: { path: { group: group.id } } }),
                visit,
            );
        else form.post(url.POST("/groups"), visit);
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label={t("index.name")}
                    required
                    data-autofocus
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <Textarea
                    label={t("index.description")}
                    autosize
                    minRows={2}
                    value={form.data.description}
                    onChange={(event) => form.setData("description", event.currentTarget.value)}
                    error={form.errors.description}
                />
                <MultiSelect
                    label={t("index.members")}
                    description={t("index.theyCanSeeEvery")}
                    data={options}
                    value={form.data.member_ids}
                    onChange={(value) => form.setData("member_ids", value)}
                    searchable
                    clearable
                    error={form.errors.member_ids}
                />
                <MultiSelect
                    label={t("index.canShareFoldersWith")}
                    description={t("index.thesePeopleCanPick")}
                    data={options}
                    value={form.data.sharer_ids}
                    onChange={(value) => form.setData("sharer_ids", value)}
                    searchable
                    clearable
                    error={form.errors.sharer_ids}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("index.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {group ? t("index.saveGroup") : t("index.createGroup")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function People({ people }: { people: Member[] }) {
    const { t } = useTranslation("groups");

    if (people.length === 0) {
        return (
            <Text size="sm" c="dimmed">
                {t("index.nobody")}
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
        title: i18n.t("groups:index.deleteTheGroup", { name: group.name }),
        children: i18n.t("groups:index.foldersSharedWithIt"),
        labels: {
            confirm: i18n.t("groups:index.deleteGroup"),
            cancel: i18n.t("groups:index.cancel"),
        },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(
                url.DELETE("/groups/{group}", { params: { path: { group: group.id } } }),
                { preserveScroll: true },
            ),
    });
}

export default function GroupsIndex(props: PageProps) {
    const { t } = useTranslation("groups");

    const [editing, setEditing] = useState<GroupItem | "new" | null>(null);

    const sections: ActionSection<GroupItem>[] = [
        {
            actions: [
                {
                    key: "edit",
                    row: true,
                    label: t("index.edit"),
                    icon: <IconPencil size={16} />,
                    run: (group) => setEditing(group),
                },
            ],
        },
        {
            actions: [
                {
                    key: "delete",
                    label: t("index.delete"),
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
                title={t("index.title")}
                description={t("index.groupsOfPeopleSuch")}
                actions={
                    <Button
                        size="sm"
                        leftSection={<IconPlus size={16} />}
                        onClick={() => setEditing("new")}
                    >
                        {t("index.newGroup")}
                    </Button>
                }
            />

            <Paper withBorder radius="sm">
                <ScrollArea>
                    <Table verticalSpacing="sm" horizontalSpacing="md" miw={640}>
                        <Table.Thead>
                            <Table.Tr>
                                <Table.Th>{t("index.group")}</Table.Th>
                                <Table.Th>{t("index.members")}</Table.Th>
                                <Table.Th>{t("index.canShareFoldersWith2")}</Table.Th>
                                <Table.Th />
                            </Table.Tr>
                        </Table.Thead>
                        <Table.Tbody>
                            {props.groups.map((group) => (
                                <Table.Tr key={group.id} {...rowProps(sections, group)}>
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
                            {t("index.noGroupsYet")}
                        </Text>
                    </Stack>
                )}
            </Paper>

            <Modal
                opened={editing !== null}
                onClose={() => setEditing(null)}
                title={
                    editing === "new"
                        ? t("index.newGroup")
                        : t("index.editGroup", { name: editing?.name ?? "" })
                }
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
