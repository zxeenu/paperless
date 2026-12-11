import { Group, Stack, Text, Title } from "@mantine/core";
import type { ReactNode } from "react";

export default function PageHeader({
    title,
    description,
    meta,
    actions,
}: {
    title: string;
    description: string;
    /** Shown between the title and the description, such as an id to copy. */
    meta?: ReactNode;
    actions?: ReactNode;
}) {
    return (
        <Group justify="space-between" align="center" gap="sm">
            <Stack gap={4} style={{ minWidth: 0 }}>
                <Title order={2}>{title}</Title>
                {meta}
                <Text size="sm" c="dimmed">
                    {description}
                </Text>
            </Stack>

            {actions}
        </Group>
    );
}
