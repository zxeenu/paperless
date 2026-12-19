import { router } from "@inertiajs/react";
import { Badge, Box, Button, Group, Stack, Text } from "@mantine/core";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import ConfigInput, {
    type ConfigChoice,
    type ConfigType,
    draftOf,
    TYPE_LABELS,
    valueOf,
} from "@/components/ConfigInput";
import { EnglishText } from "@/components/EnglishText";
/** A setting as a row shows it: a platform setting, or an organization's own. */
export type ConfigRowItem = {
    key: string;
    label: string;
    description: string;
    type: ConfigType;
    /** What a language list offers. */
    choices?: ConfigChoice[];
    value: unknown;
    default: unknown;
    /** Whether a value was chosen at this level, so it can be reset. */
    is_set: boolean;
};

/**
 * One setting, with an input that suits its type. It's saved under `basePath`. With `locked`,
 * set above this level, it's shown but can't be changed, and `locked` says why.
 */
export default function ConfigRow({
    config,
    basePath = "/organization/configs",
    locked,
    resetLabel,
}: {
    config: ConfigRowItem;
    basePath?: string;
    locked?: string;
    resetLabel?: string;
}) {
    const { t } = useTranslation("organization");

    const [draft, setDraft] = useState<unknown>(() => draftOf(config.type, config.value));
    const [error, setError] = useState<string | undefined>();
    const [saving, setSaving] = useState(false);
    const path = `${basePath}/${encodeURIComponent(config.key)}`;

    function save() {
        const value = valueOf(config.type, draft);
        if (value === undefined) {
            setError(t("configRow.thisIsnTValid"));
            return;
        }

        router.put(
            path,
            { value: value as never },
            {
                preserveScroll: true,
                onStart: () => setSaving(true),
                onFinish: () => setSaving(false),
                onSuccess: () => setError(undefined),
                onError: (errors) => setError(errors.value),
            },
        );
    }

    function reset() {
        router.delete(path, {
            preserveScroll: true,
            // What applies now comes from the page's reload.
            onSuccess: (page) => {
                const fresh = (page.props.configs as ConfigRowItem[] | undefined)?.find(
                    (item) => item.key === config.key,
                );
                setDraft(draftOf(config.type, fresh?.value ?? config.default));
                setError(undefined);
            },
        });
    }

    return (
        <Stack gap="xs">
            <Group justify="space-between" align="flex-start" wrap="nowrap">
                <Box style={{ minWidth: 0 }}>
                    <Group gap={6}>
                        <Text size="sm" fw={500}>
                            <EnglishText>{config.label}</EnglishText>
                        </Text>
                        <Badge size="xs" variant="light" color="gray" tt="none">
                            {TYPE_LABELS[config.type]}
                        </Badge>
                        {locked ? (
                            <Badge size="xs" variant="light" color="orange" tt="none">
                                {t("configRow.setByThePlatform")}
                            </Badge>
                        ) : (
                            config.is_set && (
                                <Badge size="xs" variant="light" tt="none">
                                    {t("configRow.customized")}
                                </Badge>
                            )
                        )}
                    </Group>
                    <Text size="xs" c="dimmed">
                        <EnglishText>{config.description}</EnglishText>
                    </Text>
                    <Text size="xs" c="dimmed" ff="monospace">
                        {config.key}
                    </Text>
                </Box>
            </Group>

            <ConfigInput
                type={config.type}
                draft={draft}
                onChange={setDraft}
                error={error}
                disabled={Boolean(locked)}
                choices={config.choices}
            />

            {locked ? (
                <Text size="xs" c="dimmed">
                    {locked}
                </Text>
            ) : (
                <Group justify="flex-end" gap="xs">
                    {config.is_set && (
                        <Button variant="subtle" color="gray" size="xs" onClick={reset}>
                            {resetLabel ?? t("configRow.resetToDefault")}
                        </Button>
                    )}
                    <Button size="xs" loading={saving} onClick={save}>
                        {t("configRow.save")}
                    </Button>
                </Group>
            )}
        </Stack>
    );
}
