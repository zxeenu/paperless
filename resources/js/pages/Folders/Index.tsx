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
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["FoldersPageProps"];
type FolderItem = PageProps["folders"][number];

function NewFolderForm({ onDone }: { onDone: () => void }) {
    const form = useForm({ name: "" });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post("/folders", { preserveScroll: true, onSuccess: onDone });
    }

    return (
        <form onSubmit={submit}>
            <Stack gap="md">
                <TextInput
                    label="Name"
                    description="New folders are private until you share them."
                    required
                    data-autofocus
                    value={form.data.name}
                    onChange={(event) => form.setData("name", event.currentTarget.value)}
                    error={form.errors.name}
                />
                <Group justify="flex-end">
                    <Button variant="default" onClick={onDone}>
                        Cancel
                    </Button>
                    <Button type="submit" loading={form.processing}>
                        Create folder
                    </Button>
                </Group>
            </Stack>
        </form>
    );
}

function sharingLabel(folder: FolderItem) {
    if (folder.visibility === "organization") return "Everyone";
    if (!folder.owned) return `Shared by ${folder.owner_name}`;
    if (folder.share_count) return `Shared with ${folder.share_count}`;
    return "Private";
}

function FolderCard({ folder }: { folder: FolderItem }) {
    const shared = folder.visibility === "organization" || !!folder.share_count;

    return (
        <Paper
            component={Link}
            href={`/folders/${folder.id}`}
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
                        {folder.document_count}{" "}
                        {folder.document_count === 1 ? "document" : "documents"}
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

export default function FoldersIndex({ title, folders }: PageProps) {
    const [creating, setCreating] = useState(false);

    return (
        <Stack gap="lg">
            <PageHeader
                title={title}
                description="Organize documents into folders you can share with people, groups, or everyone."
                actions={
                    <Button
                        size="sm"
                        leftSection={<IconFolderPlus size={16} stroke={1.5} />}
                        onClick={() => setCreating(true)}
                    >
                        New folder
                    </Button>
                }
            />

            <FolderSection title="My folders" folders={folders.filter((folder) => folder.owned)} />
            <FolderSection
                title="Shared with me"
                folders={folders.filter((folder) => !folder.owned)}
            />

            {folders.length === 0 && (
                <Paper withBorder radius="sm">
                    <Stack align="center" py="xl" gap="xs">
                        <IconFolder size={32} stroke={1.5} color="gray" />
                        <Text size="sm" c="dimmed">
                            No folders yet.
                        </Text>
                    </Stack>
                </Paper>
            )}

            <Modal opened={creating} onClose={() => setCreating(false)} title="New folder">
                {creating && <NewFolderForm onDone={() => setCreating(false)} />}
            </Modal>
        </Stack>
    );
}
