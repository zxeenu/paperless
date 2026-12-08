import { router } from "@inertiajs/react";
import {
    Badge,
    Box,
    Button,
    Group,
    JsonInput,
    NumberInput,
    Stack,
    Switch,
    Text,
    TextInput,
} from "@mantine/core";
import { useState } from "react";
import type { components } from "@/types/api";

type Config = components["schemas"]["ConfigItem"];

const TYPE_LABELS: Record<Config["type"], string> = {
    string: "Text",
    bool: "On / off",
    number: "Number",
    object: "JSON object",
};

/** What the input holds: objects are edited as JSON text until they're saved. */
function initialDraft(config: Config): unknown {
    return config.type === "object" ? JSON.stringify(config.value, null, 2) : config.value;
}

/** One setting, with an input that suits its type. It's saved under `basePath`. */
export default function ConfigRow({
    config,
    basePath = "/organization/configs",
}: {
    config: Config;
    basePath?: string;
}) {
    const [draft, setDraft] = useState<unknown>(() => initialDraft(config));
    const [error, setError] = useState<string | undefined>();
    const [saving, setSaving] = useState(false);
    const path = `${basePath}/${encodeURIComponent(config.key)}`;

    function save() {
        let value = draft;

        if (config.type === "object") {
            try {
                value = JSON.parse(String(draft));
            } catch {
                setError("This isn't valid JSON.");
                return;
            }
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
            onSuccess: () => {
                setDraft(
                    config.type === "object"
                        ? JSON.stringify(config.default, null, 2)
                        : config.default,
                );
                setError(undefined);
            },
        });
    }

    const input = (() => {
        switch (config.type) {
            case "bool":
                return (
                    <Switch
                        checked={Boolean(draft)}
                        onChange={(event) => setDraft(event.currentTarget.checked)}
                        label={draft ? "On" : "Off"}
                        error={error}
                    />
                );
            case "number":
                return (
                    <NumberInput
                        value={typeof draft === "number" ? draft : ""}
                        onChange={(value) => setDraft(typeof value === "number" ? value : null)}
                        error={error}
                        maw={200}
                    />
                );
            case "object":
                return (
                    <JsonInput
                        value={String(draft)}
                        onChange={setDraft}
                        formatOnBlur
                        autosize
                        minRows={3}
                        error={error}
                    />
                );
            default:
                return (
                    <TextInput
                        value={String(draft ?? "")}
                        onChange={(event) => setDraft(event.currentTarget.value)}
                        error={error}
                    />
                );
        }
    })();

    return (
        <Stack gap="xs">
            <Group justify="space-between" align="flex-start" wrap="nowrap">
                <Box style={{ minWidth: 0 }}>
                    <Group gap={6}>
                        <Text size="sm" fw={500}>
                            {config.label}
                        </Text>
                        <Badge size="xs" variant="light" color="gray" tt="none">
                            {TYPE_LABELS[config.type]}
                        </Badge>
                        {config.is_set && (
                            <Badge size="xs" variant="light" tt="none">
                                Customized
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
            </Group>

            {input}

            <Group justify="flex-end" gap="xs">
                {config.is_set && (
                    <Button variant="subtle" color="gray" size="xs" onClick={reset}>
                        Reset to default
                    </Button>
                )}
                <Button size="xs" loading={saving} onClick={save}>
                    Save
                </Button>
            </Group>
        </Stack>
    );
}
