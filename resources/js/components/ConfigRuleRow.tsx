import { router } from "@inertiajs/react";
import { Badge, Box, Button, Group, SegmentedControl, Stack, Text } from "@mantine/core";
import { useState } from "react";
import ConfigInput, { draftOf, TYPE_LABELS, valueOf } from "@/components/ConfigInput";
import type { components } from "@/types/api";

type ConfigRule = components["schemas"]["ConfigRuleItem"];
type RuleSetting = components["schemas"]["RuleSetting"];

/** What organizations may do with a setting the platform has a rule for. */
export type Access = "change" | "see" | "hidden";

export function accessOf(setting: Pick<RuleSetting, "overridable" | "hidden">): Access {
    if (setting.hidden) return "hidden";
    return setting.overridable ? "change" : "see";
}

export const ACCESS_LABELS: Record<Access, string> = {
    change: "Can change it",
    see: "Sees it, locked",
    hidden: "Hidden",
};

const ACCESS_HELP: Record<Access, string> = {
    change: "This is their starting value; each organization can choose its own.",
    see: "Organizations see this value on their Organization page and can't change it.",
    hidden: "Organizations don't see this setting at all. The value still applies to them.",
};

/** How a value reads in a sentence. */
export function describe(value: unknown): string {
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
    const [access, setAccess] = useState<Access>(accessOf(start));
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
            {
                value: value as never,
                overridable: access === "change",
                hidden: access === "hidden",
            },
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
                setAccess(accessOf(config.inherited));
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
                        <Badge
                            size="xs"
                            variant="light"
                            color={config.rule.hidden ? "grape" : undefined}
                            tt="none"
                        >
                            {
                                { change: "Set", see: "Set and locked", hidden: "Set and hidden" }[
                                    accessOf(config.rule)
                                ]
                            }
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
                    {
                        { change: "", see: ", locked", hidden: ", hidden" }[
                            accessOf(config.inherited)
                        ]
                    }
                    ).
                </Text>
            )}

            <ConfigInput type={config.type} draft={draft} onChange={setDraft} error={error} />

            <Stack gap={4}>
                <Text size="sm" fw={500}>
                    Organizations
                </Text>
                <SegmentedControl
                    size="xs"
                    value={access}
                    onChange={(value) => setAccess(value as Access)}
                    data={(Object.keys(ACCESS_LABELS) as Access[]).map((value) => ({
                        value,
                        label: ACCESS_LABELS[value],
                    }))}
                />
                <Text size="xs" c="dimmed">
                    {ACCESS_HELP[access]}
                </Text>
            </Stack>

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
