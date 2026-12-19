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
import { useTranslation } from "react-i18next";
import ConfigRow, { configRoutes } from "@/components/ConfigRow";
import ConfigRuleRow, { ACCESS_LABELS, accessOf, describe } from "@/components/ConfigRuleRow";
import PageHeader from "@/components/PageHeader";
import i18n from "@/i18n";
import { url } from "@/lib/url";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformSettingsPageProps"];
type ConfigRule = components["schemas"]["ConfigRuleItem"];
type OrganizationState = components["schemas"]["OrganizationConfigState"];
type ConfigLevel = components["schemas"]["ConfigLevel"];

const DECIDED_BY: Record<ConfigLevel, string> = {
    default: "Default",
    platform: i18n.t("platform:index.ruleForEveryOrganization"),
    platform_for_organization: i18n.t("platform:index.ruleForThisOrganization"),
    organization: i18n.t("platform:index.theOrganization"),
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
    const { t } = useTranslation("platform");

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
                    {t("index.organizationCount", { count: organizations.length })}
                    {ownRules > 0 && t("index.withTheirOwnRule", { ownRules })}
                    {hidden > 0 && t("index.hiddenFrom", { hidden })}
                </Text>
                {search.trim() === "" && (
                    <Button variant="subtle" size="compact-xs" onClick={() => setShown(!shown)}>
                        {shown ? t("index.hideOrganizations") : t("index.showOrganizations")}
                    </Button>
                )}
            </Group>

            {open &&
                (visible.length === 0 ? (
                    <Text size="xs" c="dimmed">
                        {t("index.noOrganizationMatches")}
                    </Text>
                ) : (
                    <ScrollArea>
                        <Table verticalSpacing="xs" miw={640}>
                            <Table.Thead>
                                <Table.Tr>
                                    <Table.Th>{t("index.organization")}</Table.Th>
                                    <Table.Th>{t("index.value")}</Table.Th>
                                    <Table.Th>{t("index.decidedBy")}</Table.Th>
                                    <Table.Th>{t("index.forThem")}</Table.Th>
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
                                                {t("index.edit")}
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
                title={
                    editing
                        ? t("index.for", { label: config.label, name: editing.tenant.name })
                        : undefined
                }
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
                        routes={configRoutes.tenantRules(editing.tenant.id)}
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
    configs,
    organization_configs,
    across_organizations,
}: PageProps) {
    const { t } = useTranslation("platform");

    const [search, setSearch] = useState("");

    return (
        <Stack gap="lg">
            <PageHeader
                title={t("index.platformSettingsTitle")}
                description={t("index.settingsThatApplyTo")}
            />

            <Paper withBorder radius="sm" p="md">
                <Stack gap="md">
                    {configs.map((config, index) => (
                        <Stack key={config.key} gap="md">
                            {index > 0 && <Divider />}
                            <ConfigRow config={config} routes={configRoutes.platform} />
                        </Stack>
                    ))}
                </Stack>
            </Paper>

            <Group justify="space-between" align="flex-end" gap="md">
                <Stack gap={4} style={{ flex: 1, minWidth: 280 }}>
                    <Title order={4}>{t("index.organizationSettings")}</Title>
                    <Text size="sm" c="dimmed">
                        {t("index.eachOrganizationChoosesThese")}
                    </Text>
                </Stack>
                <TextInput
                    placeholder={t("index.findAnOrganization")}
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
                            routes={configRoutes.platformRules}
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
