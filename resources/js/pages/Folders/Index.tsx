import {
    Breadcrumbs,
    Button,
    Group,
    Paper,
    SimpleGrid,
    Stack,
    Text,
    ThemeIcon,
} from "@mantine/core";
import { IconFolder, IconFolderPlus } from "@tabler/icons-react";
import PageHeader from "@/components/PageHeader";
import PlaceholderNotice from "@/components/PlaceholderNotice";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["FoldersPageProps"];

const SAMPLE_FOLDERS = [
    { name: "Contracts", documents: 24, updated: "Today" },
    { name: "HR", documents: 12, updated: "Yesterday" },
    { name: "Finance", documents: 31, updated: "This week" },
    { name: "Vendors", documents: 8, updated: "Last month" },
];

export default function FoldersIndex({ title }: PageProps) {
    return (
        <Stack gap="lg">
            <PageHeader
                title={title}
                description="Organize documents into folders your team can share."
                actions={
                    <Button
                        size="sm"
                        variant="default"
                        leftSection={<IconFolderPlus size={16} stroke={1.5} />}
                        disabled
                    >
                        New folder
                    </Button>
                }
            />

            <PlaceholderNotice>
                Folders aren't available yet. The folders below are sample data.
            </PlaceholderNotice>

            <Breadcrumbs>
                <Text size="sm" fw={500}>
                    All folders
                </Text>
            </Breadcrumbs>

            <SimpleGrid cols={{ base: 1, xs: 2, md: 3, lg: 4 }}>
                {SAMPLE_FOLDERS.map((folder) => (
                    <Paper key={folder.name} withBorder radius="sm" p="md">
                        <Group gap="sm" wrap="nowrap">
                            <ThemeIcon variant="light" color="yellow" size="xl" radius="sm">
                                <IconFolder size={22} />
                            </ThemeIcon>
                            <Stack gap={2} style={{ minWidth: 0 }}>
                                <Text size="sm" fw={600} truncate>
                                    {folder.name}
                                </Text>
                                <Text size="xs" c="dimmed">
                                    {folder.documents} documents · {folder.updated}
                                </Text>
                            </Stack>
                        </Group>
                    </Paper>
                ))}
            </SimpleGrid>
        </Stack>
    );
}
