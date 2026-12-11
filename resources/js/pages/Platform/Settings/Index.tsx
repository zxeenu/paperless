import {
    Badge,
    Button,
    Divider,
    Group,
    Modal,
    Paper,
    ScrollArea,
    Stack,
    Table,
    Text,
    TextInput,
    Title,
} from "@mantine/core";
import { IconSearch } from "@tabler/icons-react";
import { useState } from "react";
import ConfigRow from "@/components/ConfigRow";
import ConfigRuleRow, { ACCESS_LABELS, accessOf, describe } from "@/components/ConfigRuleRow";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformSettingsPageProps"];
type ConfigRule = components["schemas"]["ConfigRuleItem"];
type OrganizationState = components["schemas"]["OrganizationConfigState"];
type ConfigLevel = components["schemas"]["ConfigLevel"];

const DECIDED_BY: Record<ConfigLevel, string> = {
    default: "Default",
    platform: "Rule for every organization",
    platform_for_organization: "Rule for this organization",
    organization: "The organization",
};

function matches(state: OrganizationState, search: string) {
    const needle = search.trim().toLowerCase();
    return (
        needle === "" ||
        state.tenant.name.toLowerCase().includes(needle) ||
        state.tenant.domain.toLowerCase().includes(needle)
    );
}

/** What the organization may do with the setting, as it stands there. */
function AccessBadge({ state }: { state: OrganizationState }) {
    const access = accessOf({
        overridable: state.resolved.organization_may_change,
        hidden: state.resolved.hidden,
    });
    const color = { change: "teal", see: "gray", hidden: "grape" }[access];

    return (
        <Badge size="xs" variant="light" color={color} tt="none">
            {ACCESS_LABELS[access]}
        </Badge>
    );
}

/** One setting in every organization, each with its own rule to set or remove. */
function OrganizationsTable({
    config,
    organizations,
    search,
}: {
    config: ConfigRule;
    organizations: OrganizationState[];
    search: string;
}) {
    const [shown, setShown] = useState(false);
    const [editingId, setEditingId] = useState<string | null>(null);
    // From the latest props, so a saved rule shows straight away.
    const editing = organizations.find((state) => state.tenant.id === editingId) ?? null;
    const visible = organizations.filter((state) => matches(state, search));
    const ownRules = organizations.filter((state) => state.rule).length;
    const hidden = organizations.filter((state) => state.resolved.hidden).length;
    const open = shown || search.trim() !== "";

    return (
        <Stack gap="xs">
            <Group justify="space-between" gap="xs">
                <Text size="xs" c="dimmed">
                    {organizations.length}{" "}
                    {organizations.length === 1 ? "organization" : "organizations"}
                    {ownRules > 0 && ` · ${ownRules} with their own rule`}
                    {hidden > 0 && ` · hidden from ${hidden}`}
                </Text>
                {search.trim() === "" && (
                    <Button variant="subtle" size="compact-xs" onClick={() => setShown(!shown)}>
                        {shown ? "Hide organizations" : "Show organizations"}
                    </Button>
                )}
            </Group>

            {open &&
                (visible.length === 0 ? (
                    <Text size="xs" c="dimmed">
                        No organization matches.
                    </Text>
                ) : (
                    <ScrollArea>
                        <Table verticalSpacing="xs" miw={640}>
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>Organization</Table.Th>
                                    <Table.Th>Value</Table.Th>
                                    <Table.Th>Decided by</Table.Th>
                                    <Table.Th>For them</Table.Th>
                                    <Table.Th w={70} />
                                </Table.Tr>
                            </Table.Thead>
                            <Table.Tbody>
                                {visible.map((state) => (
                                    <Table.Tr key={state.tenant.id}>
                                        <Table.Td>
                                            <Text size="sm">{state.tenant.name}</Text>
                                            <Text size="xs" c="dimmed">
                                                {state.tenant.domain}
                                            </Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="sm">{describe(state.resolved.value)}</Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <Text size="xs" c="dimmed">
                                                {DECIDED_BY[state.resolved.decided_by]}
                                            </Text>
                                        </Table.Td>
                                        <Table.Td>
                                            <AccessBadge state={state} />
                                        </Table.Td>
                                        <Table.Td>
                                            <Button
                                                variant="subtle"
                                                size="compact-xs"
                                                onClick={() => setEditingId(state.tenant.id)}
                                            >
                                                Edit
                                            </Button>
                                        </Table.Td>
                                    </Table.Tr>
                                ))}
                            </Table.Tbody>
                        </Table>
                    </ScrollArea>
                ))}

            <Modal
                opened={editing !== null}
                onClose={() => setEditingId(null)}
                title={editing ? `${config.label} for ${editing.tenant.name}` : undefined}
                size="lg"
            >
                {editing && (
                    <ConfigRuleRow
                        key={editing.tenant.id}
                        config={{
                            ...config,
                            inherited: config.rule ?? config.inherited,
                            rule: editing.rule ?? null,
                        }}
                        basePath={`/platform/tenants/${editing.tenant.id}/config-rules`}
                        scope={editing.tenant.name}
                        inheritedFrom={
                            config.rule ? "the rule for every organization" : "the default"
                        }
                    />
                )}
            </Modal>
        </Stack>
    );
}

export default function PlatformSettingsIndex({
    title,
    configs,
    organization_configs,
    across_organizations,
}: PageProps) {
    const [search, setSearch] = useState("");

    return (
        <Stack gap="lg">
            <PageHeader
                title={title}
                description="Settings that apply to every organization on the platform."
            />

            <Paper withBorder radius="sm" p="md">
                <Stack gap="md">
                    {configs.map((config, index) => (
                        <Stack key={config.key} gap="md">
                            {index > 0 && <Divider />}
                            <ConfigRow config={config} basePath="/platform/configs" />
                        </Stack>
                    ))}
                </Stack>
            </Paper>

            <Group justify="space-between" align="flex-end" gap="md">
                <Stack gap={4} style={{ flex: 1, minWidth: 280 }}>
                    <Title order={4}>Organization settings</Title>
                    <Text size="sm" c="dimmed">
                        Each organization chooses these on its Organization page. Set a value for
                        every organization, then choose whether they can change it, only see it, or
                        not see it at all. Any organization can get its own rule, which replaces the
                        one for every organization there.
                    </Text>
                </Stack>
                <TextInput
                    placeholder="Find an organization"
                    leftSection={<IconSearch size={16} />}
                    value={search}
                    onChange={(event) => setSearch(event.currentTarget.value)}
                    w={260}
                />
            </Group>

            {organization_configs.map((config) => (
                <Paper key={config.key} withBorder radius="sm" p="md">
                    <Stack gap="md">
                        <ConfigRuleRow
                            config={config}
                            basePath="/platform/config-rules"
                            scope="every organization"
                            inheritedFrom="the default"
                        />
                        <Divider />
                        <OrganizationsTable
                            config={config}
                            organizations={
                                across_organizations.find((entry) => entry.key === config.key)
                                    ?.organizations ?? []
                            }
                            search={search}
                        />
                    </Stack>
                </Paper>
            ))}
        </Stack>
    );
}
