import { router } from "@inertiajs/react";
import {
    Badge,
    Box,
    Divider,
    Group,
    Paper,
    ScrollArea,
    Stack,
    Switch,
    Table,
    Text,
    Title,
} from "@mantine/core";
import { useState } from "react";
import PageHeader from "@/components/PageHeader";
import { formatDate } from "@/lib/format";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformFeaturesPageProps"];
type LastChange = components["schemas"]["LastChange"];

function describeChange(change: LastChange | null | undefined) {
    if (!change) return "Never switched";

    return `Switched ${formatDate(change.at)} by ${change.by_name ?? "the console"}`;
}

/** A switch that saves as soon as it's flipped, and waits for the server before moving again. */
function FeatureSwitch({ path, active, label }: { path: string; active: boolean; label: string }) {
    const [saving, setSaving] = useState(false);

    return (
        <Switch
            checked={active}
            disabled={saving}
            aria-label={label}
            onChange={(event) =>
                router.put(
                    path,
                    { active: event.currentTarget.checked },
                    {
                        preserveScroll: true,
                        onStart: () => setSaving(true),
                        onFinish: () => setSaving(false),
                    },
                )
            }
        />
    );
}

function FeatureHeading({ label, description }: { label: string; description?: string | null }) {
    return (
        <Box style={{ minWidth: 0 }}>
            <Text fw={600}>{label}</Text>
            {description && (
                <Text size="sm" c="dimmed">
                    {description}
                </Text>
            )}
        </Box>
    );
}

export default function PlatformFeaturesIndex({
    title,
    app_wide: appWide,
    per_organization: perOrganization,
    recent_changes: recentChanges,
}: PageProps) {
    return (
        <Stack gap="lg">
            <PageHeader
                title={title}
                description="Switch features on or off without a deploy. Every switch is recorded below."
            />

            <Stack gap="xs">
                <Box>
                    <Title order={4}>Platform only</Title>
                    <Text size="sm" c="dimmed">
                        For running the platform itself. These never reach organizations or their
                        members.
                    </Text>
                </Box>
                <Paper withBorder radius="sm" p="md">
                    {appWide.length === 0 ? (
                        <Text size="sm" c="dimmed">
                            No platform-only features yet.
                        </Text>
                    ) : (
                        <Stack gap="md">
                            {appWide.map((feature, index) => (
                                <Stack key={feature.name} gap="md">
                                    {index > 0 && <Divider />}
                                    <Group justify="space-between" wrap="nowrap" align="flex-start">
                                        <Stack gap={4} style={{ minWidth: 0 }}>
                                            <FeatureHeading
                                                label={feature.label}
                                                description={feature.description}
                                            />
                                            <Text size="xs" c="dimmed">
                                                {describeChange(feature.last_change)}
                                            </Text>
                                        </Stack>
                                        <FeatureSwitch
                                            path={`/platform/features/${encodeURIComponent(feature.name)}`}
                                            active={feature.active}
                                            label={`Turn ${feature.label} ${feature.active ? "off" : "on"}`}
                                        />
                                    </Group>
                                </Stack>
                            ))}
                        </Stack>
                    )}
                </Paper>
            </Stack>

            <Stack gap="xs">
                <Box>
                    <Title order={4}>Per organization</Title>
                    <Text size="sm" c="dimmed">
                        Each organization opts in on its own, including the one that runs the
                        platform. The platform's Telegram switch can only turn Telegram off
                        everywhere; it never opts an organization in.
                    </Text>
                </Box>
                {perOrganization.length === 0 ? (
                    <Paper withBorder radius="sm" p="md">
                        <Text size="sm" c="dimmed">
                            No features are switched per organization yet.
                        </Text>
                    </Paper>
                ) : (
                    perOrganization.map((feature) => (
                        <Paper key={feature.name} withBorder radius="sm" p="md">
                            <Stack gap="sm">
                                <FeatureHeading
                                    label={feature.label}
                                    description={feature.description}
                                />
                                <ScrollArea>
                                    <Table verticalSpacing="xs" miw={520}>
                                        <Table.Thead>
                                            <Table.Tr>
                                                <Table.Th>Organization</Table.Th>
                                                <Table.Th>Last switched</Table.Th>
                                                <Table.Th w={80}>On</Table.Th>
                                            </Table.Tr>
                                        </Table.Thead>
                                        <Table.Tbody>
                                            {feature.organizations.map((organization) => (
                                                <Table.Tr key={organization.tenant.id}>
                                                    <Table.Td>
                                                        <Text size="sm">
                                                            {organization.tenant.name}
                                                        </Text>
                                                        <Text size="xs" c="dimmed">
                                                            {organization.tenant.domain}
                                                        </Text>
                                                    </Table.Td>
                                                    <Table.Td>
                                                        <Text size="xs" c="dimmed">
                                                            {describeChange(
                                                                organization.last_change,
                                                            )}
                                                        </Text>
                                                    </Table.Td>
                                                    <Table.Td>
                                                        <FeatureSwitch
                                                            path={`/platform/tenants/${organization.tenant.id}/features/${encodeURIComponent(feature.name)}`}
                                                            active={organization.active}
                                                            label={`${feature.label} for ${organization.tenant.name}`}
                                                        />
                                                    </Table.Td>
                                                </Table.Tr>
                                            ))}
                                        </Table.Tbody>
                                    </Table>
                                </ScrollArea>
                            </Stack>
                        </Paper>
                    ))
                )}
            </Stack>

            <Stack gap="xs">
                <Title order={4}>Recent changes</Title>
                <Paper withBorder radius="sm" p="md">
                    {recentChanges.length === 0 ? (
                        <Text size="sm" c="dimmed">
                            Nothing has been switched yet.
                        </Text>
                    ) : (
                        <ScrollArea>
                            <Table verticalSpacing="xs" miw={600}>
                                <Table.Thead>
                                    <Table.Tr>
                                        <Table.Th>When</Table.Th>
                                        <Table.Th>Feature</Table.Th>
                                        <Table.Th>Organization</Table.Th>
                                        <Table.Th>Change</Table.Th>
                                        <Table.Th>By</Table.Th>
                                    </Table.Tr>
                                </Table.Thead>
                                <Table.Tbody>
                                    {recentChanges.map((change) => (
                                        <Table.Tr key={change.id}>
                                            <Table.Td>
                                                <Text size="sm" style={{ whiteSpace: "nowrap" }}>
                                                    {formatDate(change.at)}
                                                </Text>
                                            </Table.Td>
                                            <Table.Td>
                                                <Text size="sm">{change.feature_label}</Text>
                                            </Table.Td>
                                            <Table.Td>
                                                <Text
                                                    size="sm"
                                                    c={
                                                        change.organization_name
                                                            ? undefined
                                                            : "dimmed"
                                                    }
                                                >
                                                    {change.organization_name ?? "All"}
                                                </Text>
                                            </Table.Td>
                                            <Table.Td>
                                                <Badge
                                                    variant="light"
                                                    color={change.active ? "teal" : "gray"}
                                                >
                                                    {change.active ? "On" : "Off"}
                                                </Badge>
                                            </Table.Td>
                                            <Table.Td>
                                                <Text
                                                    size="sm"
                                                    c={change.by_name ? undefined : "dimmed"}
                                                >
                                                    {change.by_name ?? "Console"}
                                                </Text>
                                            </Table.Td>
                                        </Table.Tr>
                                    ))}
                                </Table.Tbody>
                            </Table>
                        </ScrollArea>
                    )}
                </Paper>
            </Stack>
        </Stack>
    );
}
