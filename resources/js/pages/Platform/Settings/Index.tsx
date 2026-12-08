import { Divider, Paper, Stack } from "@mantine/core";
import ConfigRow from "@/components/ConfigRow";
import PageHeader from "@/components/PageHeader";
import type { components } from "@/types/api";

type PageProps = components["schemas"]["PlatformSettingsPageProps"];

export default function PlatformSettingsIndex({ title, configs }: PageProps) {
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
        </Stack>
    );
}
