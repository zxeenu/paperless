import {
    Avatar,
    Badge,
    Box,
    Button,
    Center,
    Grid,
    Group,
    Paper,
    Stack,
    Tabs,
    Text,
    Title,
} from "@mantine/core";
import { IconPencil, IconSignature, IconUpload } from "@tabler/icons-react";
import PageHeader from "@/components/PageHeader";
import PlaceholderNotice from "@/components/PlaceholderNotice";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["SignaturesPageProps"];

const SAMPLE_REQUESTS = {
    waiting: [
        { document: "purchase-agreement.pdf", from: "Aisha Rahman", level: "Finance review" },
        { document: "nda-acme.pdf", from: "Ben Carter", level: "Initial Approval" },
    ],
    signed: [{ document: "lease-renewal.pdf", from: "Aisha Rahman", level: "Final approval" }],
};

function initials(name: string) {
    return name
        .split(" ")
        .map((part) => part[0])
        .join("")
        .slice(0, 2);
}

function RequestList({
    requests,
    signed,
}: {
    requests: (typeof SAMPLE_REQUESTS)["waiting"];
    signed?: boolean;
}) {
    return (
        <Stack gap="xs" pt="md">
            {requests.map((request) => (
                <Paper key={request.document} withBorder radius="sm" p="sm">
                    <Group justify="space-between" wrap="nowrap" gap="sm">
                        <Group gap="sm" wrap="nowrap" style={{ minWidth: 0 }}>
                            <Avatar size="md" radius="xl">
                                {initials(request.from)}
                            </Avatar>
                            <Box style={{ minWidth: 0 }}>
                                <Text size="sm" fw={500} truncate>
                                    {request.document}
                                </Text>
                                <Text size="xs" c="dimmed" truncate>
                                    From {request.from} · {request.level}
                                </Text>
                            </Box>
                        </Group>
                        {signed ? (
                            <Badge variant="light" color="teal">
                                Signed
                            </Badge>
                        ) : (
                            <Button size="xs" variant="light" disabled>
                                Review and sign
                            </Button>
                        )}
                    </Group>
                </Paper>
            ))}
        </Stack>
    );
}

export default function SignaturesIndex({ title }: PageProps) {
    return (
        <Stack gap="lg">
            <PageHeader
                title={title}
                description="Documents waiting for your signature, and your saved signature."
            />

            <PlaceholderNotice>
                Signing isn't available yet. The requests below are sample data.
            </PlaceholderNotice>

            <Grid gap="lg">
                <Grid.Col span={{ base: 12, md: 8 }}>
                    <Tabs defaultValue="waiting">
                        <Tabs.List>
                            <Tabs.Tab
                                value="waiting"
                                rightSection={
                                    <Badge size="xs" variant="filled" circle>
                                        {SAMPLE_REQUESTS.waiting.length}
                                    </Badge>
                                }
                            >
                                Waiting for me
                            </Tabs.Tab>
                            <Tabs.Tab value="signed">Signed by me</Tabs.Tab>
                        </Tabs.List>

                        <Tabs.Panel value="waiting">
                            <RequestList requests={SAMPLE_REQUESTS.waiting} />
                        </Tabs.Panel>
                        <Tabs.Panel value="signed">
                            <RequestList requests={SAMPLE_REQUESTS.signed} signed />
                        </Tabs.Panel>
                    </Tabs>
                </Grid.Col>

                <Grid.Col span={{ base: 12, md: 4 }}>
                    <Paper withBorder radius="sm" p="md">
                        <Stack gap="md">
                            <Box>
                                <Title order={4}>My signature</Title>
                                <Text size="xs" c="dimmed">
                                    Used to fill your signature boxes when you sign.
                                </Text>
                            </Box>

                            <Center
                                h={120}
                                style={{
                                    border: "1px dashed var(--mantine-color-default-border)",
                                    borderRadius: "var(--mantine-radius-sm)",
                                }}
                            >
                                <Stack align="center" gap={4}>
                                    <IconSignature size={28} stroke={1.5} color="gray" />
                                    <Text size="xs" c="dimmed">
                                        No signature saved
                                    </Text>
                                </Stack>
                            </Center>

                            <Group grow>
                                <Button
                                    variant="default"
                                    size="xs"
                                    leftSection={<IconPencil size={14} />}
                                    disabled
                                >
                                    Draw
                                </Button>
                                <Button
                                    variant="default"
                                    size="xs"
                                    leftSection={<IconUpload size={14} />}
                                    disabled
                                >
                                    Upload
                                </Button>
                            </Group>
                        </Stack>
                    </Paper>
                </Grid.Col>
            </Grid>
        </Stack>
    );
}
