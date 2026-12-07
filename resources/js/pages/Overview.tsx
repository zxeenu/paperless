import { Link } from "@inertiajs/react";
import {
    Badge,
    Button,
    Group,
    Paper,
    SimpleGrid,
    Stack,
    Text,
    ThemeIcon,
    Timeline,
    Title,
} from "@mantine/core";
import {
    IconCircleCheck,
    IconClockHour4,
    IconFilePencil,
    IconFiles,
    IconSignature,
    IconUpload,
} from "@tabler/icons-react";
import PageHeader from "@/components/PageHeader";
import PlaceholderNotice from "@/components/PlaceholderNotice";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["DashboardPageProps"];

const STATS = [
    { label: "Waiting for your signature", icon: IconSignature, color: "orange" },
    { label: "Workflows in progress", icon: IconClockHour4, color: "blue" },
    { label: "Completed this month", icon: IconCircleCheck, color: "teal" },
    { label: "Drafts", icon: IconFilePencil, color: "gray" },
];

const SAMPLE_ACTIVITY = [
    { title: "Purchase Agreement approved", detail: "All 3 levels signed", when: "2 hours ago" },
    { title: "NDA – Acme Ltd sent for signature", detail: "Initial Approval", when: "Yesterday" },
    { title: "Lease renewal.pdf uploaded", detail: "By you", when: "Monday" },
];

export default function Overview({ title }: PageProps) {
    return (
        <Stack gap="lg">
            <PageHeader
                title={title}
                description="What needs your attention across documents and workflows."
                actions={
                    <Button
                        component={Link}
                        href="/documents"
                        variant="default"
                        size="sm"
                        leftSection={<IconUpload size={16} stroke={1.5} />}
                    >
                        Upload a document
                    </Button>
                }
            />

            <PlaceholderNotice>
                The overview will summarize your organization's activity. The figures and activity
                below are placeholders.
            </PlaceholderNotice>

            <SimpleGrid cols={{ base: 1, xs: 2, md: 4 }}>
                {STATS.map(({ label, icon: Icon, color }) => (
                    <Paper key={label} withBorder radius="sm" p="md">
                        <Group justify="space-between" align="flex-start" wrap="nowrap">
                            <Stack gap={4}>
                                <Text size="xs" c="dimmed" fw={600} tt="uppercase">
                                    {label}
                                </Text>
                                <Text fz={28} fw={700} lh={1}>
                                    —
                                </Text>
                            </Stack>
                            <ThemeIcon variant="light" color={color} size="lg" radius="sm">
                                <Icon size={18} />
                            </ThemeIcon>
                        </Group>
                    </Paper>
                ))}
            </SimpleGrid>

            <SimpleGrid cols={{ base: 1, md: 2 }}>
                <Paper withBorder radius="sm" p="md">
                    <Group justify="space-between" mb="md">
                        <Title order={4}>Needs your attention</Title>
                        <Badge variant="light" color="gray">
                            Sample
                        </Badge>
                    </Group>

                    <Stack align="center" gap="xs" py="lg">
                        <IconFiles size={32} stroke={1.5} color="gray" />
                        <Text size="sm" fw={500}>
                            You're all caught up
                        </Text>
                        <Text size="xs" c="dimmed" ta="center">
                            Documents waiting for your signature will appear here.
                        </Text>
                    </Stack>
                </Paper>

                <Paper withBorder radius="sm" p="md">
                    <Group justify="space-between" mb="md">
                        <Title order={4}>Recent activity</Title>
                        <Badge variant="light" color="gray">
                            Sample
                        </Badge>
                    </Group>

                    <Timeline bulletSize={18} lineWidth={2}>
                        {SAMPLE_ACTIVITY.map((item) => (
                            <Timeline.Item key={item.title} title={item.title}>
                                <Text size="xs" c="dimmed">
                                    {item.detail} · {item.when}
                                </Text>
                            </Timeline.Item>
                        ))}
                    </Timeline>
                </Paper>
            </SimpleGrid>
        </Stack>
    );
}
