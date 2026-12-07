import { Group, Stack, Text, Title } from "@mantine/core";
import type { ReactNode } from "react";

export default function PageHeader({
    title,
    description,
    actions,
}: {
    title: string;
    description: string;
    actions?: ReactNode;
}) {
    return (
        <Group justify="space-between" align="center" gap="sm">
            <Stack gap={4} style={{ minWidth: 0 }}>
                <Title order={2}>{title}</Title>
                <Text size="sm" c="dimmed">
                    {description}
                </Text>
            </Stack>

            {actions}
        </Group>
    );
}
