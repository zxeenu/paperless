import { Divider, Paper, Stack, Text, Title } from "@mantine/core";
import ConfigRow from "@/components/ConfigRow";
import ConfigRuleRow from "@/components/ConfigRuleRow";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformSettingsPageProps"];

export default function PlatformSettingsIndex({ title, configs, organization_configs }: PageProps) {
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

            <Stack gap={4}>
                <Title order={4}>Organization settings</Title>
                <Text size="sm" c="dimmed">
                    Each organization chooses these on its Organization page. Set a value here to
                    give every organization a starting value, or lock it so they can't change it.
                    One organization can get its own value from its Settings on the Organizations
                    page.
                </Text>
            </Stack>

            <Paper withBorder radius="sm" p="md">
                <Stack gap="md">
                    {organization_configs.map((config, index) => (
                        <Stack key={config.key} gap="md">
                            {index > 0 && <Divider />}
                            <ConfigRuleRow
                                config={config}
                                basePath="/platform/config-rules"
                                scope="every organization"
                                inheritedFrom="the default"
                            />
                        </Stack>
                    ))}
                </Stack>
            </Paper>
        </Stack>
    );
}
