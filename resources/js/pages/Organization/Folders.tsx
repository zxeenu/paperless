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
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection } from "@/components/ActionMenu";
import OwnerCell from "@/components/OwnerCell";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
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
    const { t } = useTranslation("folders");

    const form = useForm({ user_id: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(url.PUT("/folders/{folder}/owner", { params: { path: { folder: folder.id } } }), {
            preserveScroll: true,
            onSuccess: onDone,
        });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Text size="sm">{t("folders.theNewOwnerCan", { name: folder.owner.name })}</Text>
                <Select
                    label={t("folders.newOwner")}
                    placeholder={t("folders.chooseAMember")}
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
                        {t("folders.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing} disabled={!form.data.user_id}>
                        {t("folders.changeOwner")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function Sharing({ folder }: { folder: Folder }) {
    const { t } = useTranslation("folders");

    return (
        <Group gap={4}>
            {folder.visibility === "organization" ? (
                <Badge variant="light" leftSection={<IconWorld size={12} />} tt="none">
                    {t("folders.everyone")}
                </Badge>
            ) : (
                <Badge variant="light" color="gray" leftSection={<IconLock size={12} />} tt="none">
                    {t("folders.chosenPeople")}
                </Badge>
            )}
            {folder.show_workflows && (
                <Badge
                    variant="light"
                    color="teal"
                    leftSection={<IconListCheck size={12} />}
                    tt="none"
                >
                    {t("folders.showsWorkflows")}
                </Badge>
            )}
        </Group>
    );
}

export default function OrganizationFolders(props: PageProps) {
    const { t } = useTranslation("folders");

    const { filters } = props;
    const [search, setSearch] = useState(filters.search);
    const [changing, setChanging] = useState<Folder | null>(null);

    const actions: ActionSection<Folder>[] = [
        {
            actions: [
                {
                    key: "owner",
                    label: t("folders.changeOwner"),
                    icon: <IconUserShare size={16} />,
                    run: (folder) => setChanging(folder),
                },
                {
                    key: "history",
                    label: t("folders.history"),
                    icon: <IconHistory size={16} />,
                    run: (folder) =>
                        router.visit(
                            url.GET("/folders/{folder}/history", {
                                params: { path: { folder: folder.id } },
                            }),
                        ),
                },
            ],
        },
    ];

    function applyFilters(next: { search?: string; orphaned?: boolean; page?: number }) {
        const term = (next.search ?? search).trim();
        const orphaned = next.orphaned ?? filters.orphaned;

        router.get(
            url.GET("/organization/folders"),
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
            <PageHeader title={t("folders.title")} description={t("folders.everyFolderInThe")} />

            <Group justify="space-between" gap="sm">
                <Switch
                    label={t("folders.onlyFoldersWhoseOwner")}
                    checked={filters.orphaned}
                    onChange={(event) => applyFilters({ orphaned: event.currentTarget.checked })}
                />
                <TextInput
                    placeholder={t("folders.searchByName")}
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => {
                        setSearch(event.currentTarget.value);
                        searchLater(event.currentTarget.value);
                    }}
                    w={{ base: "100%", sm: 260 }}
                    aria-label={t("folders.searchFolders")}
                />
            </Group>

            <Paper withBorder radius="sm">
                {props.folders.length === 0 ? (
                    <Stack align="center" py="xl" px="md" gap="xs">
                        <IconFolder size={32} stroke={1.5} color="gray" />
                        <Text size="sm" fw={500}>
                            {filtered ? t("folders.noFoldersMatch") : t("folders.noFoldersYet")}
                        </Text>
                    </Stack>
                ) : (
                    <ScrollArea>
                        <Table verticalSpacing="sm" horizontalSpacing="md" miw={760}>
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>{t("folders.folder")}</Table.Th>
                                    <Table.Th>{t("folders.owner")}</Table.Th>
                                    <Table.Th>{t("folders.sharedWith")}</Table.Th>
                                    <Table.Th>{t("folders.documents")}</Table.Th>
                                    <Table.Th>{t("folders.created")}</Table.Th>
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
                                                        {t("folders.leftTheOrganization")}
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
                                                    label={t("folders.folderActions")}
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
                    {t("count", { count: props.total })}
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
                title={
                    changing ? t("folders.changeTheOwnerOf", { name: changing.name }) : undefined
                }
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
