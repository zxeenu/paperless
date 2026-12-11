import { router } from "@inertiajs/react";
import { Button, Group, Select, Stack, Text } from "@mantine/core";
import { useState } from "react";

/** The organization's timezone, chosen from every IANA name. */
export default function TimezoneForm({
    timezone,
    timezones,
}: {
    timezone: string;
    timezones: string[];
}) {
    const [value, setValue] = useState(timezone);
    const [error, setError] = useState<string | undefined>();
    const [saving, setSaving] = useState(false);

    function save() {
        router.put(
            "/organization/timezone",
            { timezone: value },
            {
                preserveScroll: true,
                onStart: () => {
                    setSaving(true);
                    setError(undefined);
                },
                onError: (errors) => setError(errors.timezone),
                onFinish: () => setSaving(false),
            },
        );
    }

    return (
        <Stack gap="sm">
            <Select
                label="Timezone"
                data={timezones}
                value={value}
                onChange={(next) => next && setValue(next)}
                searchable
                allowDeselect={false}
                nothingFoundMessage="No timezone by that name"
                error={error}
            />
            <Text size="xs" c="dimmed">
                Times are kept in UTC. Signed copies show each time in UTC and in this timezone.
            </Text>
            <Group justify="flex-end">
                <Button onClick={save} loading={saving} disabled={value === timezone}>
                    Save timezone
                </Button>
            </Group>
        </Stack>
    );
}
