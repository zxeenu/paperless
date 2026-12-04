import { router } from "@inertiajs/react";
import { useEcho } from "@laravel/echo-react";
import {
    Badge,
    Button,
    Drawer,
    Group,
    Pagination,
    Paper,
    ScrollArea,
    Stack,
    Table,
    Text,
    Title,
} from "@mantine/core";
import { IconDownload, IconPlus, IconUpload } from "@tabler/icons-react";
import { useState } from "react";
import DocumentUpload from "@/components/DocumentUpload";
import { api } from "@/lib/api";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["DocumentsPageProps"];

function formatDate(value: string | null): string {
    if (!value) return "—";

    return new Intl.DateTimeFormat(undefined, {
        dateStyle: "medium",
        timeStyle: "short",
    }).format(new Date(value));
}

function DocumentUploadListener({ documentId }: { documentId: number }) {
    useEcho<{ document_id: number }>(`documents.${documentId}`, ".DocumentUploaded", (event) => {
        console.log("Document uploaded:", event.document_id);
        router.reload();
    });

    return null;
}

function DocumentRow({ document }: { document: PageProps["documents"][number] }) {
    async function download() {
        const { data, error } = await api.GET("/documents/{document}/download-link", {
            params: {
                path: {
                    document: document.id.toString(),
                },
            },
        });

        if (error) {
            throw new Error("Failed to generate download URL");
        }

        window.open(data.url, "_blank", "noopener,noreferrer");
    }

    return (
        <Table.Tr>
            <Table.Td>
                <Text fw={500}>{document.original_filename}</Text>
            </Table.Td>

            <Table.Td>
                <Text size="sm" c="dimmed">
                    {document.content_type}
                </Text>
            </Table.Td>

            <Table.Td>
                <Text size="sm">{formatDate(document.upload_started)}</Text>
            </Table.Td>

            <Table.Td>
                <Badge color={document.upload_ended ? "green" : "yellow"} variant="light">
                    {document.upload_ended ? "Uploaded" : "Uploading"}
                </Badge>

                {!document.upload_ended && <DocumentUploadListener documentId={document.id} />}
            </Table.Td>

            <Table.Td>
                <Button
                    size="xs"
                    variant="light"
                    leftSection={<IconDownload size={14} />}
                    disabled={!document.upload_ended}
                    onClick={download}
                >
                    Download
                </Button>
            </Table.Td>
        </Table.Tr>
    );
}

export default function Documents(props: PageProps) {
    const [uploadOpened, setUploadOpened] = useState(false);

    function handleUploaded() {
        setUploadOpened(false);
        router.reload();
    }

    function changePage(page: number) {
        router.get(
            window.location.pathname,
            { page },
            {
                preserveState: true,
                preserveScroll: true,
                replace: true,
            },
        );
    }

    return (
        <>
            <Stack p="xl" gap="lg">
                <Group justify="space-between" align="center">
                    <div>
                        <Title order={2}>Documents</Title>
                        <Text c="dimmed" size="sm">
                            Manage your uploaded documents.
                        </Text>
                    </div>

                    <Button
                        leftSection={<IconPlus size={16} />}
                        onClick={() => setUploadOpened(true)}
                    >
                        Upload document
                    </Button>
                </Group>

                <Paper withBorder radius="md">
                    <ScrollArea>
                        <Table highlightOnHover verticalSpacing="md">
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>Filename</Table.Th>
                                    <Table.Th>Type</Table.Th>
                                    <Table.Th>Uploaded</Table.Th>
                                    <Table.Th>Status</Table.Th>
                                </Table.Tr>
                            </Table.Thead>

                            <Table.Tbody>
                                {props.documents.length === 0 ? (
                                    <Table.Tr>
                                        <Table.Td colSpan={4}>
                                            <Stack align="center" py="xl" gap="xs">
                                                <IconUpload size={32} stroke={1.5} />
                                                <Text fw={500}>No documents yet</Text>
                                                <Text size="sm" c="dimmed">
                                                    Upload your first document to get started.
                                                </Text>
                                            </Stack>
                                        </Table.Td>
                                    </Table.Tr>
                                ) : (
                                    props.documents.map((document) => (
                                        <DocumentRow key={document.id} document={document} />
                                    ))
                                )}
                            </Table.Tbody>
                        </Table>
                    </ScrollArea>

                    <Group justify="space-between" p="md">
                        <Text size="sm" c="dimmed">
                            {props.total} document{props.total === 1 ? "" : "s"}
                        </Text>

                        <Pagination
                            value={props.current_page}
                            total={props.last_page}
                            onChange={changePage}
                            disabled={props.last_page <= 1}
                        />
                    </Group>
                </Paper>
            </Stack>

            <Drawer
                opened={uploadOpened}
                onClose={() => setUploadOpened(false)}
                position="right"
                size="lg"
                title="Upload document"
            >
                <Stack gap="lg">
                    <Text size="sm" c="dimmed">
                        Select a document to upload.
                    </Text>

                    <DocumentUpload onUploaded={handleUploaded} />
                </Stack>
            </Drawer>
        </>
    );
}
