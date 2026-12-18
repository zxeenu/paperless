import { JsonInput, NumberInput, Switch, TextInput } from "@mantine/core";
import { useTranslation } from "react-i18next";
import i18n from "@/i18n";
import type { components } from "@/types/api";
export type ConfigType = components["schemas"]["ConfigType"];

export const TYPE_LABELS: Record<ConfigType, string> = {
    string: "Text",
    bool: "On / off",
    number: "Number",
    object: i18n.t("organization:configInput.jsonObject"),
};

/** What an input holds: objects are edited as JSON text until they're saved. */
export function draftOf(type: ConfigType, value: unknown): unknown {
    return type === "object" ? JSON.stringify(value, null, 2) : value;
}

/** The value to save from a draft, or `undefined` when an object's JSON doesn't parse. */
export function valueOf(type: ConfigType, draft: unknown): unknown {
    if (type !== "object") return draft;

    try {
        return JSON.parse(String(draft));
    } catch {
        return undefined;
    }
}

/** An input that suits a setting's type. */
export default function ConfigInput({
    type,
    draft,
    onChange,
    error,
    disabled,
}: {
    type: ConfigType;
    draft: unknown;
    onChange: (draft: unknown) => void;
    error?: string;
    disabled?: boolean;
}) {
    const { t } = useTranslation("organization");

    switch (type) {
        case "bool":
            return (
                <Switch
                    checked={Boolean(draft)}
                    onChange={(event) => onChange(event.currentTarget.checked)}
                    label={draft ? t("configInput.on") : t("configInput.off")}
                    error={error}
                    disabled={disabled}
                />
            );
        case "number":
            return (
                <NumberInput
                    value={typeof draft === "number" ? draft : ""}
                    onChange={(value) => onChange(typeof value === "number" ? value : null)}
                    error={error}
                    maw={200}
                    disabled={disabled}
                />
            );
        case "object":
            return (
                <JsonInput
                    value={String(draft)}
                    onChange={onChange}
                    formatOnBlur
                    autosize
                    minRows={3}
                    error={error}
                    disabled={disabled}
                />
            );
        default:
            return (
                <TextInput
                    value={String(draft ?? "")}
                    onChange={(event) => onChange(event.currentTarget.value)}
                    error={error}
                    disabled={disabled}
                />
            );
    }
}
