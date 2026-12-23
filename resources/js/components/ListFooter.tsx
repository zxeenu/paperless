import { Group, Pagination, Text } from "@mantine/core";

/**
 * A paged list's count and pages. `always` keeps it under the list with one page too, its pages
 * greyed out; otherwise it shows only once there's a second page.
 */
export default function ListFooter({
    label,
    page,
    lastPage,
    onChange,
    always = false,
}: {
    label: string;
    page: number;
    lastPage: number;
    onChange: (page: number) => void;
    always?: boolean;
}) {
    if (always) {
        return (
            <Group justify="space-between" align="center">
                <Text size="xs" c="dimmed">
                    {label}
                </Text>
                <Pagination
                    size="sm"
                    value={page}
                    total={lastPage}
                    onChange={onChange}
                    disabled={lastPage <= 1}
                />
            </Group>
        );
    }

    if (lastPage <= 1) return null;

    return (
        <Group justify="space-between">
            <Text size="sm" c="dimmed">
                {label}
            </Text>
            <Pagination total={lastPage} value={page} onChange={onChange} />
        </Group>
    );
}
