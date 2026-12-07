import {
    Badge,
    Box,
    Group,
    Paper,
    SegmentedControl,
    Stack,
    Table,
    Text,
    TextInput,
} from "@mantine/core";
import { IconSearch } from "@tabler/icons-react";
import { useState } from "react";
import PageHeader from "@/components/PageHeader";
import PlaceholderNotice from "@/components/PlaceholderNotice";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["WorkflowsPageProps"];

const FILTERS = [
    { value: "all", label: "All" },
    { value: "draft", label: "Drafts" },
    { value: "pending", label: "In progress" },
    { value: "approved", label: "Approved" },
    { value: "rejected", label: "Rejected" },
];

const STATUS_COLORS: Record<string, string> = {
    draft: "gray",
    pending: "blue",
    approved: "teal",
    rejected: "red",
};

const SAMPLE_WORKFLOWS = [
    {
        name: "Purchase Agreement – Approval",
        document: "purchase-agreement.pdf",
        status: "pending",
        level: "Level 2 of 3",
        updated: "Today",
    },
    {
        name: "NDA – Acme Ltd",
        document: "nda-acme.pdf",
        status: "draft",
        level: "Not started",
        updated: "Yesterday",
    },
    {
        name: "Lease renewal",
        document: "lease-renewal.pdf",
        status: "approved",
        level: "Completed",
        updated: "3 days ago",
    },
    {
        name: "Vendor onboarding",
        document: "vendor-form.pdf",
        status: "rejected",
        level: "Rejected at level 1",
        updated: "Last week",
    },
];

export default function WorkflowsIndex({ title }: PageProps) {
    const [filter, setFilter] = useState("all");

    const workflows = SAMPLE_WORKFLOWS.filter(
        (workflow) => filter === "all" || workflow.status === filter,
    );

    return (
        <Stack gap="lg">
            <PageHeader
                title={title}
                description="Track every approval and signature workflow in your organization."
            />

            <PlaceholderNotice>
                This list will show your organization's workflows. The rows below are sample data,
                and workflows are still started from the documents list.
            </PlaceholderNotice>

            <Group justify="space-between" gap="sm">
                <Box style={{ overflowX: "auto", maxWidth: "100%" }}>
                    <SegmentedControl value={filter} onChange={setFilter} data={FILTERS} />
                </Box>
                <TextInput
                    placeholder="Search workflows"
                    leftSection={<IconSearch size={16} />}
                    disabled
                    w={{ base: "100%", sm: 260 }}
                />
            </Group>

            <Paper withBorder radius="sm" style={{ overflowX: "auto" }}>
                <Table verticalSpacing="sm" highlightOnHover miw={640}>
                    <Table.Thead>
                        <Table.Tr>
                            <Table.Th>Workflow</Table.Th>
                            <Table.Th>Status</Table.Th>
                            <Table.Th>Progress</Table.Th>
                            <Table.Th>Updated</Table.Th>
                        </Table.Tr>
                    </Table.Thead>
                    <Table.Tbody>
                        {workflows.map((workflow) => (
                            <Table.Tr key={workflow.name}>
                                <Table.Td>
                                    <Text size="sm" fw={500}>
                                        {workflow.name}
                                    </Text>
                                    <Text size="xs" c="dimmed">
                                        {workflow.document}
                                    </Text>
                                </Table.Td>
                                <Table.Td>
                                    <Badge
                                        variant="light"
                                        color={STATUS_COLORS[workflow.status]}
                                        size="sm"
                                    >
                                        {FILTERS.find((item) => item.value === workflow.status)
                                            ?.label ?? workflow.status}
                                    </Badge>
                                </Table.Td>
                                <Table.Td>
                                    <Text size="sm">{workflow.level}</Text>
                                </Table.Td>
                                <Table.Td>
                                    <Text size="sm" c="dimmed">
                                        {workflow.updated}
                                    </Text>
                                </Table.Td>
                            </Table.Tr>
                        ))}
                        {workflows.length === 0 && (
                            <Table.Tr>
                                <Table.Td colSpan={4}>
                                    <Text size="sm" c="dimmed" ta="center" py="md">
                                        No workflows match this filter.
                                    </Text>
                                </Table.Td>
                            </Table.Tr>
                        )}
                    </Table.Tbody>
                </Table>
            </Paper>
        </Stack>
    );
}
