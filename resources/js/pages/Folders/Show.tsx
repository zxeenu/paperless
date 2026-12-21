import { Link, router, useForm } from "@inertiajs/react";
import {
    Anchor,
    Badge,
    Breadcrumbs,
    Button,
    Group,
    Modal,
    MultiSelect,
    Paper,
    Radio,
    ScrollArea,
    SegmentedControl,
    Stack,
    Switch,
    Table,
    Text,
    TextInput,
    Tooltip,
} from "@mantine/core";
import { modals } from "@mantine/modals";
import {
    IconExternalLink,
    IconFileText,
    IconFolderMinus,
    IconHistory,
    IconListCheck,
    IconLock,
    IconPencil,
    IconPlus,
    IconShare,
    IconTrash,
    IconWorld,
} from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import ActionMenu, { type ActionSection, rowProps } from "@/components/ActionMenu";
import PageHeader from "@/components/PageHeader";
import { DeadlineBadge, WorkflowStatusBadge } from "@/components/WorkflowBadges";
import WorkflowProgress from "@/components/WorkflowProgress";
import i18n from "@/i18n";
import { openDocument } from "@/lib/documents";
import { formatDate } from "@/lib/format";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["FolderPageProps"];
type Folder = PageProps["folder"];
type FolderDocument = PageProps["documents"][number];
type Sharing = components["schemas"]["FolderSharing"];
type DocumentOption = PageProps["addable_documents"][number];
type FolderWorkflow = PageProps["workflows"][number];

type Dialog = "add" | "share" | "rename" | null;

function AddDocumentsForm({
    folder,
    documents,
    onDone,
}: {
    folder: Folder;
    documents: DocumentOption[];
    onDone: () => void;
}) {
    const { t } = useTranslation("folders");

    const form = useForm({ document_ids: [] as string[] });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(
            url.POST("/folders/{folder}/documents", { params: { path: { folder: folder.id } } }),
            { preserveScroll: true, onSuccess: onDone },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <MultiSelect
                    label={t("show.documents")}
                    description={t("show.everyoneWhoCanSee")}
                    placeholder={documents.length === 0 ? t("show.noDocumentsLeftTo") : undefined}
                    data={documents.map((document) => ({
                        value: document.id,
                        label: document.original_filename,
                    }))}
                    value={form.data.document_ids}
                    onChange={(value) => form.setData("document_ids", value)}
                    searchable
                    clearable
                    data-autofocus
                    error={form.errors.document_ids}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("show.cancel")}
                    </Button>
                    <Button
                        type="submit"
                        loading={form.processing}
                        disabled={form.data.document_ids.length === 0}
                    >
                        {t("show.addToFolder")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function ShareForm({
    folder,
    sharing,
    onDone,
}: {
    folder: Folder;
    sharing: Sharing;
    onDone: () => void;
}) {
    const { t } = useTranslation("folders");

    const form = useForm({
        visibility: folder.visibility,
        user_ids: sharing.user_ids,
        group_ids: sharing.group_ids,
        adding_user_ids: sharing.adding_user_ids,
        adding_group_ids: sharing.adding_group_ids,
        show_workflows: folder.show_workflows,
    });
    const memberLabel = (id: string) => {
        const member = sharing.members.find((option) => option.id === id);
        return member ? `${member.name} (${member.email})` : id;
    };
    const groupLabel = (id: string) =>
        sharing.groups.find((option) => option.id === id)?.name ?? id;
    const organizationLocked =
        !sharing.can_share_with_organization && folder.visibility !== "organization";

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(
            url.PUT("/folders/{folder}/sharing", { params: { path: { folder: folder.id } } }),
            { preserveScroll: true, onSuccess: onDone },
        );
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <Radio.Group
                    label={t("show.whoCanSeeIt")}
                    value={form.data.visibility}
                    onChange={(value) => form.setData("visibility", value as Folder["visibility"])}
                    error={form.errors.visibility}
                >
                    <Stack gap="xs" mt="xs">
                        <Radio
                            value="private"
                            label={t("show.onlyThePeopleAnd")}
                            description={t("show.andYou")}
                        />
                        <Radio
                            value="organization"
                            label={t("show.everyoneInTheOrganization")}
                            description={organizationLocked ? t("show.youArenTAllowed") : undefined}
                            disabled={organizationLocked}
                        />
                    </Stack>
                </Radio.Group>
                <MultiSelect
                    label={t("show.people")}
                    data={sharing.members.map((member) => ({
                        value: member.id,
                        label: `${member.name} (${member.email})`,
                    }))}
                    value={form.data.user_ids}
                    onChange={(value) =>
                        form.setData((data) => ({
                            ...data,
                            user_ids: value,
                            adding_user_ids: data.adding_user_ids.filter((id) =>
                                value.includes(id),
                            ),
                        }))
                    }
                    searchable
                    clearable
                    error={form.errors.user_ids}
                />
                <MultiSelect
                    label={t("show.groups")}
                    description={sharing.groups.length === 0 ? t("show.youHavenTBeen") : undefined}
                    data={sharing.groups.map((group) => ({
                        value: group.id,
                        label: group.name,
                        disabled: !group.shareable && !form.data.group_ids.includes(group.id),
                    }))}
                    value={form.data.group_ids}
                    onChange={(value) =>
                        form.setData((data) => ({
                            ...data,
                            group_ids: value,
                            adding_group_ids: data.adding_group_ids.filter((id) =>
                                value.includes(id),
                            ),
                        }))
                    }
                    disabled={sharing.groups.length === 0}
                    searchable
                    clearable
                    error={form.errors.group_ids}
                />
                <MultiSelect
                    label={t("show.whoCanAddDocuments")}
                    description={t("show.ofThePeopleAnd")}
                    placeholder={
                        form.data.user_ids.length + form.data.group_ids.length === 0
                            ? t("show.shareItWithSomeone")
                            : undefined
                    }
                    data={[
                        ...form.data.user_ids.map((id) => ({
                            value: `user:${id}`,
                            label: memberLabel(id),
                        })),
                        ...form.data.group_ids.map((id) => ({
                            value: `group:${id}`,
                            label: t("show.group", { id: groupLabel(id) }),
                        })),
                    ]}
                    value={[
                        ...form.data.adding_user_ids.map((id) => `user:${id}`),
                        ...form.data.adding_group_ids.map((id) => `group:${id}`),
                    ]}
                    onChange={(value) =>
                        form.setData((data) => ({
                            ...data,
                            adding_user_ids: value
                                .filter((entry) => entry.startsWith("user:"))
                                .map((entry) => entry.slice("user:".length)),
                            adding_group_ids: value
                                .filter((entry) => entry.startsWith("group:"))
                                .map((entry) => entry.slice("group:".length)),
                        }))
                    }
                    disabled={form.data.user_ids.length + form.data.group_ids.length === 0}
                    searchable
                    clearable
                    error={form.errors.adding_user_ids ?? form.errors.adding_group_ids}
                />
                <Switch
                    label={t("show.showWorkflows")}
                    description={t("show.everyoneWhoCanSee2")}
                    checked={form.data.show_workflows}
                    onChange={(event) =>
                        form.setData("show_workflows", event.currentTarget.checked)
                    }
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("show.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {t("show.saveSharing")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function RenameForm({ folder, onDone }: { folder: Folder; onDone: () => void }) {
    const { t } = useTranslation("folders");

    const form = useForm({ name: folder.name });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.patch(url.PATCH("/folders/{folder}", { params: { path: { folder: folder.id } } }), {
            preserveScroll: true,
            onSuccess: onDone,
        });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label={t("show.name")}
                    required
                    data-autofocus
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("show.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {t("show.rename")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function deleteFolder(folder: Folder) {
    modals.openConfirmModal({
        title: i18n.t("folders:show.deleteTheFolder", { name: folder.name }),
        children: i18n.t("folders:show.itsDocumentsArenT"),
        labels: {
            confirm: i18n.t("folders:show.deleteFolder"),
            cancel: i18n.t("folders:show.cancel"),
        },
        confirmProps: { color: "red" },
        onConfirm: () =>
            router.delete(
                url.DELETE("/folders/{folder}", { params: { path: { folder: folder.id } } }),
            ),
    });
}

function sharedWithLabel({ people, groups }: PageProps["shared_with"]): string {
    return [...people, ...groups.map((group) => `${group} (group)`)].join(", ");
}

function WorkflowsTable({ workflows }: { workflows: FolderWorkflow[] }) {
    const { t } = useTranslation("folders");

    return (
        <Paper withBorder radius="sm">
            <ScrollArea>
                <Table highlightOnHover verticalSpacing="sm" horizontalSpacing="md" miw={760}>
                    <Table.Thead>
                        <Table.Tr>
                            <Table.Th>{t("show.workflow")}</Table.Th>
                            <Table.Th>{t("show.status")}</Table.Th>
                            <Table.Th>{t("show.progress")}</Table.Th>
                            <Table.Th>{t("show.startedBy")}</Table.Th>
                            <Table.Th>{t("show.started")}</Table.Th>
                        </Table.Tr>
                    </Table.Thead>
                    <Table.Tbody>
                        {workflows.map((workflow) => (
                            <Table.Tr key={workflow.id}>
                                <Table.Td>
                                    <Stack gap={2}>
                                        <Anchor
                                            component={Link}
                                            href={url.GET(
                                                "/workflows/{document_workflow}/approvals",
                                                {
                                                    params: {
                                                        path: { document_workflow: workflow.id },
                                                    },
                                                },
                                            )}
                                            size="sm"
                                            fw={500}
                                            lineClamp={1}
                                            c="inherit"
                                        >
                                            {workflow.name}
                                        </Anchor>
                                        <Group gap={4} wrap="nowrap">
                                            <IconFileText size={14} stroke={1.5} color="gray" />
                                            <Text size="xs" c="dimmed" lineClamp={1}>
                                                {workflow.document.original_filename}
                                            </Text>
                                        </Group>
                                    </Stack>
                                </Table.Td>
                                <Table.Td>
                                    <Stack gap={4} align="flex-start">
                                        <WorkflowStatusBadge status={workflow.status} />
                                        <DeadlineBadge deadlineAt={workflow.deadline_at} />
                                    </Stack>
                                </Table.Td>
                                <Table.Td>
                                    <WorkflowProgress workflow={workflow} />
                                </Table.Td>
                                <Table.Td>
                                    <Text size="sm">{workflow.created_by.name}</Text>
                                </Table.Td>
                                <Table.Td>
                                    <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                        {formatDate(workflow.started_at ?? workflow.created_at)}
                                    </Text>
                                </Table.Td>
                            </Table.Tr>
                        ))}
                    </Table.Tbody>
                </Table>
            </ScrollArea>
            {workflows.length === 0 && (
                <Stack align="center" py="xl" gap="xs">
                    <IconListCheck size={32} stroke={1.5} color="gray" />
                    <Text size="sm" c="dimmed">
                        {t("show.noWorkflowsOnThis")}
                    </Text>
                </Stack>
            )}
        </Paper>
    );
}

export default function FoldersShow({
    folder,
    documents,
    workflows,
    can,
    shared_with,
    sharing,
    addable_documents,
}: PageProps) {
    const { t } = useTranslation("folders");

    const sharedCount = shared_with.people.length + shared_with.groups.length;

    const [dialog, setDialog] = useState<Dialog>(null);
    const [mode, setMode] = useState<"documents" | "workflows">("documents");
    const showingWorkflows = folder.show_workflows && mode === "workflows";
    const close = () => setDialog(null);

    const sections: ActionSection<FolderDocument>[] = [
        {
            actions: [
                {
                    key: "open",
                    row: true,
                    label: t("show.open"),
                    icon: <IconExternalLink size={16} />,
                    run: (document) => openDocument(document.id),
                },
            ],
        },
        {
            hidden: (document) => !document.removable,
            actions: [
                {
                    key: "remove",
                    label: t("show.takeOutOfFolder"),
                    icon: <IconFolderMinus size={16} />,
                    color: "red",
                    run: (document) =>
                        router.delete(
                            url.DELETE("/folders/{folder}/documents/{document}", {
                                params: { path: { folder: folder.id, document: document.id } },
                            }),
                            {
                                preserveScroll: true,
                            },
                        ),
                },
            ],
        },
    ];

    return (
        <Stack gap="lg">
            <Breadcrumbs>
                <Anchor component={Link} href={url.GET("/folders")} size="sm">
                    {t("show.folders")}
                </Anchor>
                <Text size="sm" fw={500}>
                    {folder.name}
                </Text>
            </Breadcrumbs>

            <PageHeader
                title={folder.name}
                description={
                    folder.owned
                        ? t("show.yourFolder")
                        : t("show.sharedWithYouBy", { ownerName: folder.owner_name })
                }
                actions={
                    <Group gap="xs">
                        {can.add_documents && (
                            <Button
                                size="sm"
                                leftSection={<IconPlus size={16} />}
                                onClick={() => setDialog("add")}
                            >
                                {t("show.addDocuments")}
                            </Button>
                        )}
                        {can.view_history && (
                            <Button
                                size="sm"
                                variant="default"
                                component={Link}
                                href={url.GET("/folders/{folder}/history", {
                                    params: { path: { folder: folder.id } },
                                })}
                                leftSection={<IconHistory size={16} />}
                            >
                                {t("show.history")}
                            </Button>
                        )}
                        {folder.owned && (
                            <>
                                <Button
                                    size="sm"
                                    variant="default"
                                    leftSection={<IconShare size={16} />}
                                    onClick={() => setDialog("share")}
                                >
                                    {t("show.share")}
                                </Button>
                                <Button
                                    size="sm"
                                    variant="default"
                                    leftSection={<IconPencil size={16} />}
                                    onClick={() => setDialog("rename")}
                                >
                                    {t("show.rename")}
                                </Button>
                                <Button
                                    size="sm"
                                    variant="default"
                                    color="red"
                                    leftSection={<IconTrash size={16} />}
                                    onClick={() => deleteFolder(folder)}
                                >
                                    {t("show.delete")}
                                </Button>
                            </>
                        )}
                    </Group>
                }
            />

            <Group gap="xs">
                {folder.visibility === "organization" ? (
                    <Badge variant="light" leftSection={<IconWorld size={12} />} tt="none">
                        {t("show.everyoneInTheOrganization")}
                    </Badge>
                ) : sharedCount > 0 ? (
                    <Tooltip label={sharedWithLabel(shared_with)} multiline maw={360}>
                        <Badge
                            variant="light"
                            color="gray"
                            leftSection={<IconLock size={12} />}
                            tt="none"
                        >
                            {t("show.sharedWith", { sharedCount })}
                        </Badge>
                    </Tooltip>
                ) : (
                    <Badge
                        variant="light"
                        color="gray"
                        leftSection={<IconLock size={12} />}
                        tt="none"
                    >
                        {t("show.private")}
                    </Badge>
                )}
                {sharedCount > 0 && folder.visibility !== "organization" && (
                    <Text size="xs" c="dimmed">
                        {sharedWithLabel(shared_with)}
                    </Text>
                )}
            </Group>

            {folder.show_workflows && (
                <SegmentedControl
                    value={mode}
                    onChange={(value) => setMode(value as typeof mode)}
                    data={[
                        {
                            value: "documents",
                            label: t("show.documents2", { length: documents.length }),
                        },
                        {
                            value: "workflows",
                            label: t("show.workflows", { length: workflows.length }),
                        },
                    ]}
                    w="fit-content"
                />
            )}

            {showingWorkflows ? (
                <WorkflowsTable workflows={workflows} />
            ) : (
                <Paper withBorder radius="sm">
                    <ScrollArea>
                        <Table verticalSpacing="sm" horizontalSpacing="md" miw={560}>
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>{t("show.document")}</Table.Th>
                                    <Table.Th>{t("show.uploadedBy")}</Table.Th>
                                    <Table.Th>{t("show.added")}</Table.Th>
                                    <Table.Th />
                                </Table.Tr>
                            </Table.Thead>
                            <Table.Tbody>
                                {documents.map((document) => (
                                    <Table.Tr key={document.id} {...rowProps(sections, document)}>
                                        <Table.Td>
                                            <Group gap="sm" wrap="nowrap">
                                                <IconFileText
                                                    size={20}
                                                    stroke={1.5}
                                                    color="gray"
                                                    style={{ flexShrink: 0 }}
                                                />
                                                <Text size="sm" fw={500} truncate>
                                                    {document.original_filename}
                                                </Text>
                                            </Group>
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm">{document.uploader_name ?? "—"}</Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm">{formatDate(document.filed_at)}</Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <Group justify="flex-end">
                                                <ActionMenu item={document} sections={sections} />
                                            </Group>
                                        </Table.Td>
                                    </Table.Tr>
                                ))}
                            </Table.Tbody>
                        </Table>
                    </ScrollArea>
                    {documents.length === 0 && (
                        <Stack align="center" py="xl" gap="xs">
                            <IconFileText size={32} stroke={1.5} color="gray" />
                            <Text size="sm" c="dimmed">
                                {t("show.noDocumentsInThis")}
                            </Text>
                        </Stack>
                    )}
                </Paper>
            )}

            <Modal
                opened={dialog === "add"}
                onClose={close}
                title={t("show.addDocuments")}
                size="lg"
            >
                {dialog === "add" && (
                    <AddDocumentsForm
                        folder={folder}
                        documents={addable_documents}
                        onDone={close}
                    />
                )}
            </Modal>
            <Modal
                opened={dialog === "share"}
                onClose={close}
                title={t("show.share2", { name: folder.name })}
                size="lg"
            >
                {dialog === "share" && sharing && (
                    <ShareForm folder={folder} sharing={sharing} onDone={close} />
                )}
            </Modal>
            <Modal opened={dialog === "rename"} onClose={close} title={t("show.renameFolder")}>
                {dialog === "rename" && <RenameForm folder={folder} onDone={close} />}
            </Modal>
        </Stack>
    );
}
