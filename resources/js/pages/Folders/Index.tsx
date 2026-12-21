import { Link, useForm } from "@inertiajs/react";
import {
    Badge,
    Button,
    Group,
    Modal,
    Paper,
    SimpleGrid,
    Stack,
    Text,
    TextInput,
    ThemeIcon,
    Title,
} from "@mantine/core";
import { IconFolder, IconFolderPlus, IconUsers, IconWorld } from "@tabler/icons-react";
import { type FormEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import PageHeader from "@/components/PageHeader";
import i18n from "@/i18n";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["FoldersPageProps"];
type FolderItem = PageProps["folders"][number];

function NewFolderForm({ onDone }: { onDone: () => void }) {
    const { t } = useTranslation("folders");

    const form = useForm({ name: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url.POST("/folders"), { preserveScroll: true, onSuccess: onDone });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label={t("index.name")}
                    description={t("index.newFoldersArePrivate")}
                    required
                    data-autofocus
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        {t("index.cancel")}
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        {t("index.createFolder")}
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function sharingLabel(folder: FolderItem) {
    if (folder.visibility === "organization") return i18n.t("folders:folders.everyone");
    if (!folder.owned) return i18n.t("folders:index.sharedBy", { ownerName: folder.owner_name });
    if (folder.share_count)
        return i18n.t("folders:index.sharedWith", { shareCount: folder.share_count });
    return i18n.t("folders:show.private");
}

function FolderCard({ folder }: { folder: FolderItem }) {
    const { t } = useTranslation("folders");

    const shared = folder.visibility === "organization" || !!folder.share_count;

    return (
        <Paper
            component={Link}
            href={url.GET("/folders/{folder}", { params: { path: { folder: folder.id } } })}
            withBorder
            radius="sm"
            p="md"
            style={{ color: "inherit", textDecoration: "none" }}
        >
            <Group gap="sm" wrap="nowrap">
                <ThemeIcon variant="light" color="yellow" size="xl" radius="sm">
                    <IconFolder size={22} />
                </ThemeIcon>
                <Stack gap={2} style={{ minWidth: 0 }}>
                    <Text fw={500} truncate>
                        {folder.name}
                    </Text>
                    <Text size="xs" c="dimmed">
                        {t("index.documentCount", { count: folder.document_count })}
                    </Text>
                    <Badge
                        size="xs"
                        variant="light"
                        color={shared || !folder.owned ? "blue" : "gray"}
                        leftSection={
                            folder.visibility === "organization" ? (
                                <IconWorld size={10} />
                            ) : (
                                <IconUsers size={10} />
                            )
                        }
                        tt="none"
                    >
                        {sharingLabel(folder)}
                    </Badge>
                </Stack>
            </Group>
        </Paper>
    );
}

function FolderSection({ title, folders }: { title: string; folders: FolderItem[] }) {
    if (folders.length === 0) return null;

    return (
        <Stack gap="sm">
            <Title order={5}>{title}</Title>
            <SimpleGrid cols={{ base: 1, xs: 2, md: 3, lg: 4 }}>
                {folders.map((folder) => (
                    <FolderCard key={folder.id} folder={folder} />
                ))}
            </SimpleGrid>
        </Stack>
    );
}

export default function FoldersIndex({ folders }: PageProps) {
    const { t } = useTranslation("folders");

    const [creating, setCreating] = useState(false);

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("index.title")}
                description={t("index.organizeDocumentsIntoFolders")}
                actions={
                    <Button
                        size="sm"
                        leftSection={<IconFolderPlus size={16} stroke={1.5} />}
                        onClick={() => setCreating(true)}
                    >
                        {t("index.newFolder")}
                    </Button>
                }
            />

            <FolderSection
                title={t("index.myFolders")}
                folders={folders.filter((folder) => folder.owned)}
            />
            <FolderSection
                title={t("index.sharedWithMe")}
                folders={folders.filter((folder) => !folder.owned)}
            />

            {folders.length === 0 && (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" gap="xs">
                        <IconFolder size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed">
                            {t("index.noFoldersYet")}
                        </Text>
                    </Stack>
                </Paper>
            )}

            <Modal
                opened={creating}
                onClose={() => setCreating(false)}
                title={t("index.newFolder")}
            >
                {creating && <NewFolderForm onDone={() => setCreating(false)} />}
            </Modal>
        </Stack>
    );
}
