import { router } from "@inertiajs/react";
import { Badge, Box, Button, Checkbox, Group, Stack, Text } from "@mantine/core";
import { useState } from "react";
import ConfigInput, { draftOf, TYPE_LABELS, valueOf } from "@/components/ConfigInput";
import type { components } from "@/types/api";

type ConfigRule = components["schemas"]["ConfigRuleItem"];

/** How a value reads in a sentence. */
function describe(value: unknown): string {
    if (typeof value === "boolean") return value ? "on" : "off";
    if (value === "") return "empty";
    return typeof value === "string" ? `“${value}”` : JSON.stringify(value);
}

/**
 * The platform's rule for one organization setting: a value, and whether the organization may
 * change it. `scope` names who it applies to, such as "every organization". Saved under `basePath`.
 */
export default function ConfigRuleRow({
    config,
    basePath,
    scope,
    inheritedFrom,
}: {
    config: ConfigRule;
    basePath: string;
    scope: string;
    /** Where the value without this rule comes from, such as "the default". */
    inheritedFrom: string;
}) {
    const start = config.rule ?? config.inherited;
    const [draft, setDraft] = useState<unknown>(() => draftOf(config.type, start.value));
    const [overridable, setOverridable] = useState(start.overridable);
    const [error, setError] = useState<string | undefined>();
    const [saving, setSaving] = useState(false);
    const path = `${basePath}/${encodeURIComponent(config.key)}`;

    function save() {
        const value = valueOf(config.type, draft);
        if (value === undefined) {
            setError("This isn't valid JSON.");
            return;
        }

        router.put(
            path,
            { value: value as never, overridable },
            {
                preserveScroll: true,
                onStart: () => setSaving(true),
                onFinish: () => setSaving(false),
                onSuccess: () => setError(undefined),
                onError: (errors) => setError(errors.value),
            },
        );
    }

    function remove() {
        router.delete(path, {
            preserveScroll: true,
            onSuccess: () => {
                setDraft(draftOf(config.type, config.inherited.value));
                setOverridable(config.inherited.overridable);
                setError(undefined);
            },
        });
    }

    return (
        <Stack gap="xs">
            <Box style={{ minWidth: 0 }}>
                <Group gap={6}>
                    <Text size="sm" fw={500}>
                        {config.label}
                    </Text>
                    <Badge size="xs" variant="light" color="gray" tt="none">
                        {TYPE_LABELS[config.type]}
                    </Badge>
                    {config.rule && (
                        <Badge size="xs" variant="light" tt="none">
                            {config.rule.overridable ? "Set" : "Set and locked"}
                        </Badge>
                    )}
                </Group>
                <Text size="xs" c="dimmed">
                    {config.description}
                </Text>
                <Text size="xs" c="dimmed" ff="monospace">
                    {config.key}
                </Text>
            </Box>

            {!config.rule && (
                <Text size="xs" c="dimmed">
                    Not set for {scope}: {inheritedFrom} applies ({describe(config.inherited.value)}
                    {config.inherited.overridable ? "" : ", locked"}).
                </Text>
            )}

            <ConfigInput type={config.type} draft={draft} onChange={setDraft} error={error} />

            <Checkbox
                label="Organizations may change this"
                description={
                    overridable
                        ? "This is their starting value; each organization can choose its own."
                        : "Organizations see this value and can't change it."
                }
                checked={overridable}
                onChange={(event) => setOverridable(event.currentTarget.checked)}
            />

            <Group justify="flex-end" gap="xs">
                {config.rule && (
                    <Button variant="subtle" color="gray" size="xs" onClick={remove}>
                        Remove rule
                    </Button>
                )}
                <Button size="xs" loading={saving} onClick={save}>
                    {config.rule ? "Save" : `Set for ${scope}`}
                </Button>
            </Group>
        </Stack>
    );
}
