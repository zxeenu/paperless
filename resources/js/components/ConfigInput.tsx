import {
    JsonInput,
    MultiSelect,
    NumberInput,
    Select,
    Switch,
    Textarea,
    TextInput,
} from "@mantine/core";
import { useTranslation } from "react-i18next";
import i18n from "@/i18n";
import type { components } from "@/types/api";
export type ConfigType = components["schemas"]["ConfigType"];
export type ConfigChoice = components["schemas"]["ConfigChoice"];

export const TYPE_LABELS: Record<ConfigType, string> = {
    string: i18n.t("organization:configInput.text"),
    text: i18n.t("organization:configInput.lines"),
    bool: i18n.t("organization:configInput.onOff"),
    number: i18n.t("organization:configInput.number"),
    object: i18n.t("organization:configInput.jsonObject"),
    language_list: i18n.t("organization:configInput.languages"),
    choice: i18n.t("organization:configInput.choice"),
    language: i18n.t("organization:configInput.language"),
};

/** What an input holds for a setting's value. */
export type ConfigDraft = string | number | boolean | null | string[];

/** What an input holds: objects are edited as JSON text until they're saved. */
export function draftOf(type: ConfigType, value: unknown): ConfigDraft {
    return type === "object" ? JSON.stringify(value, null, 2) : (value as ConfigDraft);
}

/** The value to save from a draft, or `undefined` when an object's JSON doesn't parse. */
export function valueOf(type: ConfigType, draft: ConfigDraft): unknown {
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
    choices = [],
}: {
    type: ConfigType;
    draft: ConfigDraft;
    onChange: (draft: ConfigDraft) => void;
    error?: string;
    disabled?: boolean;
    /** What a language list offers. */
    choices?: ConfigChoice[];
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
        case "language_list":
            return (
                <MultiSelect
                    data={choices}
                    // A language turned off since is left out, and dropped if the setting is saved again.
                    value={(Array.isArray(draft) ? draft : []).filter((code) =>
                        choices.some((choice) => choice.value === code),
                    )}
                    onChange={onChange}
                    placeholder={t("configInput.englishOnly")}
                    nothingFoundMessage={t("configInput.noOtherLanguages")}
                    clearable
                    error={error}
                    disabled={disabled}
                />
            );
        case "choice":
            return (
                <Select
                    data={choices}
                    value={typeof draft === "string" ? draft : null}
                    onChange={(value) => value !== null && onChange(value)}
                    allowDeselect={false}
                    error={error}
                    disabled={disabled}
                    maw={320}
                />
            );
        case "language":
            return (
                <Select
                    data={choices}
                    // A language turned off since is left out, and dropped if the setting is saved again.
                    value={choices.some((choice) => choice.value === draft) ? String(draft) : null}
                    onChange={(value) => onChange(value ?? "")}
                    placeholder={t("configInput.noneEnglishOnly")}
                    nothingFoundMessage={t("configInput.noOtherLanguages")}
                    clearable
                    error={error}
                    disabled={disabled}
                    maw={320}
                />
            );
        case "text":
            return (
                <Textarea
                    value={String(draft ?? "")}
                    onChange={(event) => onChange(event.currentTarget.value)}
                    autosize
                    minRows={3}
                    error={error}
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
