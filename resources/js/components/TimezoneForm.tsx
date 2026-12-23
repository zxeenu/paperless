import { useForm } from "@inertiajs/react";
import { Button, Group, Select, Stack, Text } from "@mantine/core";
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

    const form = useForm({ timezone });

    function save() {
        form.put(url.PUT("/organization/timezone"), {
            preserveScroll: true,
            onStart: () => form.clearErrors(),
        });
    }

    return (
        <Stack gap="sm">
            <Select
                label={t("timezoneForm.timezone")}
                data={timezones}
                value={form.data.timezone}
                onChange={(next) => next && form.setData("timezone", next)}
                searchable
                allowDeselect={false}
                nothingFoundMessage={t("timezoneForm.noTimezoneByThat")}
                error={form.errors.timezone}
            />
            <Text size="xs" c="dimmed">
                {t("timezoneForm.timesAreKeptIn")}
            </Text>
            <Group justify="flex-end">
                <Button
                    onClick={save}
                    loading={form.processing}
                    disabled={form.data.timezone === timezone}
                >
                    {t("timezoneForm.saveTimezone")}
                </Button>
            </Group>
        </Stack>
    );
}
