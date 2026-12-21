import { Skeleton, Stack } from "@mantine/core";

/**
 * A properties panel while it loads: label-and-value rows the shape of what's coming, so the panel
 * doesn't jump from a spinner to its full height.
 */
const ROWS = [
    { id: "a", width: "80%" },
    { id: "b", width: "80%" },
    { id: "c", width: "55%" },
    { id: "d", width: "80%" },
    { id: "e", width: "80%" },
    { id: "f", width: "55%" },
];

export default function PanelSkeleton() {
    return (
        <Stack gap="md" py="xs" aria-busy>
            {ROWS.map((row) => (
                <Stack key={row.id} gap={6}>
                    <Skeleton height={10} width="30%" radius="sm" />
                    <Skeleton height={14} width={row.width} radius="sm" />
                </Stack>
            ))}
        </Stack>
    );
}
