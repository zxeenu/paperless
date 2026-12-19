import { router } from "@inertiajs/react";
import { Button, Group, Select, Stack, Text } from "@mantine/core";
import { useState } from "react";

import { useTranslation } from "react-i18next";
import { url } from "@/lib/url";
/** The organization's timezone, chosen from every IANA name. */
export default function TimezoneForm({
    timezone,
    timezones,
}: {
    timezone: string;
    timezones: string[];
}) {
    const { t } = useTranslation("settings");

    const [value, setValue] = useState(timezone);
    const [error, setError] = useState<string | undefined>();
    const [saving, setSaving] = useState(false);

    function save() {
        router.put(
            url.PUT("/organization/timezone"),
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
                label={t("timezoneForm.timezone")}
                data={timezones}
                value={value}
                onChange={(next) => next && setValue(next)}
                searchable
                allowDeselect={false}
                nothingFoundMessage={t("timezoneForm.noTimezoneByThat")}
                error={error}
            />
            <Text size="xs" c="dimmed">
                {t("timezoneForm.timesAreKeptIn")}
            </Text>
            <Group justify="flex-end">
                <Button onClick={save} loading={saving} disabled={value === timezone}>
                    {t("timezoneForm.saveTimezone")}
                </Button>
            </Group>
        </Stack>
    );
}
