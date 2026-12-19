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
import { url } from "@/lib/url";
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

/** Where a setting is saved and reset, by its key. */
export type ConfigRoutes = { save: (key: string) => string; reset: (key: string) => string };

/** The routes of each level's settings: the organization's own, and the platform's. */
export const configRoutes = {
    organization: {
        save: (key) => url.PUT("/organization/configs/{key}", { params: { path: { key } } }),
        reset: (key) => url.DELETE("/organization/configs/{key}", { params: { path: { key } } }),
    },
    platform: {
        save: (key) => url.PUT("/platform/configs/{key}", { params: { path: { key } } }),
        reset: (key) => url.DELETE("/platform/configs/{key}", { params: { path: { key } } }),
    },
    platformRules: {
        save: (key) => url.PUT("/platform/config-rules/{key}", { params: { path: { key } } }),
        reset: (key) => url.DELETE("/platform/config-rules/{key}", { params: { path: { key } } }),
    },
    tenantRules: (tenant: string): ConfigRoutes => ({
        save: (key) =>
            url.PUT("/platform/tenants/{tenant}/config-rules/{key}", {
                params: { path: { tenant, key } },
            }),
        reset: (key) =>
            url.DELETE("/platform/tenants/{tenant}/config-rules/{key}", {
                params: { path: { tenant, key } },
            }),
    }),
} satisfies Record<string, ConfigRoutes | ((tenant: string) => ConfigRoutes)>;

/**
 * One setting, with an input that suits its type. It's saved through `routes`. With `locked`,
 * set above this level, it's shown but can't be changed, and `locked` says why.
 */
export default function ConfigRow({
    config,
    routes = configRoutes.organization,
    locked,
    resetLabel,
}: {
    config: ConfigRowItem;
    routes?: ConfigRoutes;
    locked?: string;
    resetLabel?: string;
}) {
    const { t } = useTranslation("organization");

    const [draft, setDraft] = useState<unknown>(() => draftOf(config.type, config.value));
    const [error, setError] = useState<string | undefined>();
    const [saving, setSaving] = useState(false);

    function save() {
        const value = valueOf(config.type, draft);
        if (value === undefined) {
            setError(t("configRow.thisIsnTValid"));
            return;
        }

        router.put(
            routes.save(config.key),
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
        router.delete(routes.reset(config.key), {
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
